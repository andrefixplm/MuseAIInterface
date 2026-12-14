use crate::domain::{BridgeConnectionState, MuseLiveSnapshot, SettingsReading};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Composer,
    Reviewed,
    Schedule,
    RunTask,
}

fn composer_ok(raw: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(raw)
        .is_ok_and(|value| value.get("ok").and_then(|v| v.as_bool()) == Some(true))
}

/// Comandos enviados pela HUD `egui` para o motor assíncrono Tokio/CDP.
#[derive(Debug, Clone)]
pub enum BridgeCommand {
    LaunchDedicatedAppWindow {
        port: u16,
    },
    ConnectExistingCdp {
        port: u16,
    },
    Disconnect,
    WakeCloudVm,
    SendChatMessage {
        source: Source,
        content: String,
        route: Option<String>,
    },
    /// Rotas aceitas: `/`, `/feed`, `/ideas`, `/goals`, `/library/artifacts`,
    /// `panel:<Atividade|Aprovações|Identidade>` e `settings:<seção>`.
    NavigateMuseRoute {
        route: String,
    },
    SyncNow,
    /// Abre as Configurações da muse.ai, lê cota, permissões, dispositivos,
    /// canais, cofre e conectores, e fecha de novo.
    RefreshSettings,
}

/// Eventos assíncronos devolvidos pelo motor CDP para a HUD `egui`.
#[derive(Debug, Clone)]
pub enum BridgeEvent {
    Submission {
        source: Source,
        submitted: bool,
    },
    ConnectionStateChanged(BridgeConnectionState),
    DomSnapshotReceived(MuseLiveSnapshot),
    SettingsRead(SettingsReading),
    VmWakeResult {
        ok: bool,
        status_code: u16,
        detail: String,
    },
    BridgeLog(String),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CdpTarget {
    #[serde(default)]
    url: String,
    #[serde(default)]
    r#type: String,
    #[serde(default)]
    web_socket_debugger_url: String,
}

#[derive(Debug, Serialize)]
struct CdpEvaluateRequest<'a> {
    id: u64,
    method: &'static str,
    params: CdpEvaluateParams<'a>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CdpEvaluateParams<'a> {
    expression: &'a str,
    await_promise: bool,
    return_by_value: bool,
}

/// Tempo máximo para scripts curtos (snapshot, envio de mensagem).
const EVAL_TIMEOUT_SHORT: Duration = Duration::from_secs(8);
/// Intervalo entre leituras enquanto se espera a muse.ai reagir a um clique.
/// A espera fica no Rust: em janela escondida o navegador segura os timers do JS.
const POLL_STEP: Duration = Duration::from_millis(250);
/// Quantas leituras tentar antes de desistir de uma seção (~4 s).
const POLL_TRIES: u32 = 16;

/// Constrói o payload JSON-RPC `Runtime.evaluate` padrão do Chrome DevTools Protocol.
pub fn build_runtime_evaluate_payload(id: u64, expression: &str) -> serde_json::Value {
    let req = CdpEvaluateRequest {
        id,
        method: "Runtime.evaluate",
        params: CdpEvaluateParams {
            expression,
            await_promise: true,
            return_by_value: true,
        },
    };
    serde_json::to_value(req).unwrap_or_else(|_| serde_json::json!({}))
}

/// Funções JS compartilhadas: quebra em linhas, acha e lê a janela de Configurações.
/// `__mnReadSettings` só lê o que a seção aberta mostra; nada é presumido.
const SETTINGS_READER_JS: &str = r#"
const __mnLines = (el) => ((el && el.innerText) || '').split('\n').map(s => s.trim()).filter(Boolean);
const __mnFindSettings = () => Array.from(document.querySelectorAll('[role="dialog"]'))
  .find(d => { const l = __mnLines(d); return l.includes('Configurações') && l.includes('Sair'); }) || null;
const __mnReadSettings = (opts) => {
  opts = opts || {};
  const d = __mnFindSettings();
  if (!d) return null;
  const all = __mnLines(d);
  const page = all.slice(all.lastIndexOf('Sair') + 1);
  const out = { page: page[0] || '' };
  const bars = Array.from(d.querySelectorAll('[role="progressbar"]'));
  if (bars.length) {
    const plan = bars.find(b => b.getAttribute('aria-label') !== 'Tokens adicionais') || null;
    const bonus = bars.find(b => b.getAttribute('aria-label') === 'Tokens adicionais') || null;
    const card = bars[0].closest('[data-slot="settings-card-item"]') || d;
    const cl = __mnLines(card);
    const num = (b) => { if (!b) return null; const v = parseFloat(b.getAttribute('aria-valuenow')); return isNaN(v) ? null : v; };
    const bi = cl.indexOf('Tokens adicionais');
    out.usage = {
      plan_label: plan ? (plan.getAttribute('aria-label') || '') : '',
      plan_pct: num(plan),
      plan_reset: cl.find(x => /redefinid|reinicia|renova/i.test(x)) || '',
      bonus_pct: num(bonus),
      bonus_detail: cl.find(x => /restam/i.test(x)) || '',
      bonus_expiry: (bi >= 0 && cl[bi + 1] && !/restam|%/i.test(cl[bi + 1])) ? cl[bi + 1] : ''
    };
  }
  const title = out.page;
  if (title === 'Permissões') {
    const n = (k) => { const j = page.indexOf(k); return (j >= 0 && /^\d+$/.test(page[j + 1] || '')) ? Number(page[j + 1]) : null; };
    out.permissions = {
      connectors: n('Conectores'), sites: n('Sites'), spaces: n('Espaços'),
      scheduled_tasks: n('Tarefas programadas'), direct_network_protocols: n('Protocolos de rede direta')
    };
  } else if (title === 'Dispositivos') {
    const j = page.indexOf('Telefones e computadores');
    const rest = j >= 0 ? page.slice(j + 1) : [];
    const devs = [];
    for (let k = 0; k + 1 < rest.length; k += 2) devs.push({ name: rest[k], detail: rest[k + 1] });
    out.devices = devs;
  } else if (title === 'Canais de mensagens') {
    const j = page.indexOf('Conectado');
    const a = page.indexOf('Disponível');
    const conn = j < 0 ? [] : page.slice(j + 1, a > j ? a : undefined);
    const avail = a < 0 ? [] : page.slice(a + 1);
    out.channels = conn.filter(x => x.length < 40).map(n => ({ name: n, connected: true }))
      .concat(avail.filter(x => x.length < 40).map(n => ({ name: n, connected: false })));
  } else if (/^Armazenamento seguro/.test(title)) {
    const j = page.indexOf('Senhas');
    const rest = j >= 0 ? page.slice(j + 1) : [];
    const c = [];
    for (let k = 0; k + 1 < rest.length; k += 2) c.push({ domain: rest[k], account_mask: rest[k + 1] });
    out.credentials = c;
  } else if (title === 'Conectores' && opts.connectedTab) {
    const j = page.indexOf('Conectado');
    const rest = j >= 0 ? page.slice(j + 1) : [];
    const c = [];
    let name = null, custom = false;
    for (const line of rest) {
      if (line === 'Ver') {
        if (name) c.push({ name: custom ? name + ' (personalizado)' : name, connected: true });
        name = null; custom = false;
      } else if (line === 'Personalizado') {
        custom = true;
      } else {
        name = line; custom = false;
      }
    }
    out.connectors = c;
  }
  return out;
};
"#;

/// Gera o script somente leitura que extrai o estado real do DOM do `https://muse.ai/`.
/// Lê só o que estiver visível na hora; o que não estiver na tela volta vazio.
pub fn build_dom_snapshot_script() -> String {
    format!(
        r#"(() => {{
{reader}
  const html = document.documentElement;
  const tracePolicy = html ? (html.getAttribute('data-hatch-initial-trace-policy') || '') : '';
  const loginGateBtn = document.querySelector('button[aria-label="Entrar"], form input[placeholder*="celular"]');
  const composer = document.querySelector('textarea[aria-label="Mensagem"]');
  const dock = document.querySelector('[data-testid="hatch-dock-rail"]');
  const isLoggedIn = Boolean(composer || dock) && tracePolicy !== 'hatch.login' && !loginGateBtn;

  let agentName = '';
  let agentStatus = '';
  let scheduledTasksTotal = null;
  const scheduledTasks = [];
  let soulUpdated = null, memoryUpdated = null;
  const statusPanel = document.querySelector('[data-testid="hatch-status-panel-sliding-surface"]');
  if (statusPanel) {{
    const txt = __mnLines(statusPanel);
    if (txt.length > 0 && txt[0].length < 40) agentName = txt[0];
    const procLine = txt.find(l => /processando|ocioso|aguardando|conectado/i.test(l));
    if (procLine) agentStatus = procLine.replace(/^[^\wÀ-ÿ]+/, '').trim();

    const hdr = Array.from(statusPanel.querySelectorAll('[data-slot="collapsible-trigger"]'))
      .find(b => /^\d+ tarefas? programadas?$/.test((b.innerText || '').trim()));
    if (hdr) {{
      scheduledTasksTotal = parseInt(hdr.innerText, 10);
      for (const b of statusPanel.querySelectorAll('[data-pel-click="status_task_context_menu_open"] button')) {{
        const l = __mnLines(b);
        if (l.length) scheduledTasks.push({{ title: l[0], next_run: l[1] || '', schedule: l.slice(2).join(' · ') }});
      }}
    }}

    const dateAfter = (label) => {{
      const i = txt.indexOf(label);
      if (i < 0) return null;
      for (let j = i + 1; j < Math.min(i + 4, txt.length); j++) if (/^\d{{2}}\.\d{{2}}\.\d{{2}}$/.test(txt[j])) return txt[j];
      return null;
    }};
    soulUpdated = dateAfter('SOUL');
    memoryUpdated = dateAfter('MEMÓRIA');
  }}

  const messages = [];
  for (const el of Array.from(document.querySelectorAll('[data-message-item="true"]'))) {{
    const id = el.getAttribute('data-message-id') || '';
    const role = el.getAttribute('data-message-role') || 'assistant';
    const text = (el.innerText || '').trim();
    if (id && text) messages.push({{ id, role, text }});
  }}

  const toastNotifications = [];
  const notifRegion = document.querySelector('section[aria-label^="Notifications"], [role="region"][aria-label^="Notifications"]');
  if (notifRegion) {{
    for (const item of Array.from(notifRegion.querySelectorAll('li, [data-sonner-toast]'))) {{
      const t = (item.innerText || '').trim();
      if (t) toastNotifications.push(t.slice(0, 300));
    }}
  }}

  const inviteBtn = document.querySelector('[data-testid="hatch-invite-friends-button"]');
  const switcherBtn = document.querySelector('[data-testid="hatch-chat-switcher-trigger"]');
  const unreadActivityBadge = Boolean(
    (inviteBtn && (inviteBtn.getAttribute('aria-label') || '').includes('nova atividade')) ||
    (switcherBtn && (switcherBtn.getAttribute('aria-label') || '').includes('nova atividade'))
  );

  let goals = null;
  if (location.pathname.startsWith('/goals')) {{
    goals = Array.from(document.querySelectorAll('button[data-goal-row-id]')).map(b => {{
      const l = __mnLines(b);
      return {{ title: l[0] || '', detail: l.slice(1).join(' ').slice(0, 300) }};
    }}).filter(g => g.title);
  }}

  let feed = null;
  if (location.pathname.startsWith('/feed')) {{
    feed = Array.from(document.querySelectorAll('article[data-testid="hatch-feed-unit"]')).slice(0, 30).map(a => {{
      const h = a.querySelector('h2, h3');
      const title = h ? (h.innerText || '').trim() : '';
      const l = __mnLines(a).filter(x => x !== title);
      return {{ title, summary: (l.find(x => x.length > 40) || '').slice(0, 300) }};
    }}).filter(f => f.title);
  }}

  return JSON.stringify({{
    url: location.href,
    title: document.title || '',
    trace_policy: tracePolicy,
    is_logged_in: isLoggedIn,
    agent_name: agentName,
    agent_status: agentStatus,
    unread_activity_badge: unreadActivityBadge,
    messages,
    toast_notifications: toastNotifications,
    scheduled_tasks_total: scheduledTasksTotal,
    scheduled_tasks: scheduledTasks,
    soul_updated: soulUpdated,
    memory_updated: memoryUpdated,
    goals,
    feed,
    settings: __mnReadSettings()
  }});
}})()"#,
        reader = SETTINGS_READER_JS
    )
}

/// Embrulha um corpo JS síncrono com as funções de leitura das Configurações.
/// Nenhum passo usa timers: a espera entre passos é feita no Rust.
fn settings_step(body: &str) -> String {
    format!("(() => {{\n{}\n{}\n}})()", SETTINGS_READER_JS, body)
}

/// Passo 1 da leitura: recusa se você estiver digitando; senão abre as Configurações (Ctrl+,).
pub fn build_settings_open_script() -> String {
    settings_step(
        r#"const ae = document.activeElement;
if (ae && (ae.tagName === 'TEXTAREA' || ae.tagName === 'INPUT' || ae.isContentEditable)) {
  const v = (ae.value !== undefined ? ae.value : ae.textContent) || '';
  if (v.trim()) return JSON.stringify({ skipped: 'você está digitando na muse.ai; leitura adiada' });
}
const wasOpen = !!__mnFindSettings();
if (!wasOpen) document.body.dispatchEvent(new KeyboardEvent('keydown', { key: ',', code: 'Comma', ctrlKey: true, bubbles: true }));
return JSON.stringify({ was_open: wasOpen });"#,
    )
}

/// Clica num item da janela de Configurações (seção do menu ou aba, ex.: "Conectado").
pub fn build_settings_click_script(name: &str) -> String {
    let name_json = serde_json::to_string(name).unwrap_or_else(|_| "\"\"".to_string());
    settings_step(&format!(
        r#"const d = __mnFindSettings();
if (!d) return JSON.stringify({{ ok: false, reason: 'Configurações fechada' }});
const b = Array.from(d.querySelectorAll('button, a, [role="tab"]')).find(e => (e.innerText || '').trim() === {name_json});
if (!b) return JSON.stringify({{ ok: false, reason: 'item não encontrado' }});
b.click();
return JSON.stringify({{ ok: true }});"#
    ))
}

/// Lê a seção aberta das Configurações (`{"page": ""}` se a janela não estiver aberta).
pub fn build_settings_read_script(connected_tab: bool) -> String {
    settings_step(&format!(
        "return JSON.stringify(__mnReadSettings({{ connectedTab: {} }}) || {{ page: '' }});",
        connected_tab
    ))
}

/// Fecha a janela de Configurações.
pub fn build_settings_close_script() -> String {
    "(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true })); return '{}'; })()".to_string()
}

/// Garante que a conversa principal está aberta (o painel da agente aparece nela;
/// nas conversas paralelas `/thread/...` ele pode não existir).
/// Devolve `{"clicked": true}` se precisou voltar para a conversa principal.
pub fn build_ensure_chat_script() -> &'static str {
    r#"(() => {
  const panel = document.querySelector('[data-testid="hatch-status-panel-sliding-surface"]');
  if (panel) return JSON.stringify({ clicked: false });
  const chat = document.querySelector('[data-testid="hatch-nav-chat"]');
  if (chat) chat.click();
  return JSON.stringify({ clicked: !!chat });
})()"#
}

/// Clica numa aba do painel da agente (Atividade, Aprovações ou Identidade).
pub fn build_panel_tab_script(tab: &str) -> String {
    let tab_json = serde_json::to_string(tab).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(() => {{
  const panel = document.querySelector('[data-testid="hatch-status-panel-sliding-surface"]');
  if (!panel) return JSON.stringify({{ ok: false, reason: 'painel da agente fechado na muse.ai' }});
  const btn = Array.from(panel.querySelectorAll('button')).find(b => b.getAttribute('aria-label') === {tab_json});
  if (!btn) return JSON.stringify({{ ok: false, reason: 'aba não encontrada' }});
  btn.click();
  return JSON.stringify({{ ok: true }});
}})()"#
    )
}

/// Gera a expressão JS para pedir o wake da VM via `POST /api/hatch/vm/wake`.
/// Observação: a própria muse.ai envia `vm_id` nesse corpo; o app não conhece
/// esse id, então o servidor pode recusar. O resultado é mostrado como veio.
pub fn build_wake_vm_script() -> &'static str {
    r#"(async () => {
  try {
    const resp = await fetch('/api/hatch/vm/wake', {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: '{}'
    });
    const text = await resp.text();
    return JSON.stringify({ ok: resp.ok, status: resp.status, detail: text.slice(0, 240) });
  } catch (e) {
    return JSON.stringify({ ok: false, status: 0, detail: String(e) });
  }
})()"#
}

/// Passo 1 do envio: preenche `textarea[aria-label="Mensagem"]`.
pub fn build_send_message_script(content: &str) -> String {
    let encoded = serde_json::to_string(content).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(() => {{
  const ta = document.querySelector('textarea[aria-label="Mensagem"][data-hatch-composer-prehydration-input="true"]')
    || document.querySelector('textarea[aria-label="Mensagem"]');
  if (!ta) return JSON.stringify({{ ok: false, reason: 'Composer textarea não encontrado' }});

  const setter = Object.getOwnPropertyDescriptor(window.HTMLTextAreaElement.prototype, 'value').set;
  setter.call(ta, {encoded});
  ta.dispatchEvent(new Event('input', {{ bubbles: true }}));
  ta.dispatchEvent(new Event('change', {{ bubbles: true }}));
  return JSON.stringify({{ ok: true }});
}})()"#
    )
}

/// Passo 2 do envio: aperta o botão de enviar (ou Enter no campo).
pub fn build_submit_message_script() -> &'static str {
    r#"(() => {
  const slotBtn = document.querySelector('[data-hatch-composer-action-slot="true"] button');
  if (slotBtn && slotBtn.disabled) return JSON.stringify({ ok: false });
  if (slotBtn) { slotBtn.click(); return JSON.stringify({ ok: true, method: 'button' }); }
  const ta = document.querySelector('textarea[aria-label="Mensagem"]');
  if (!ta) return JSON.stringify({ ok: false, reason: 'Composer textarea não encontrado' });
  ta.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', bubbles: true }));
  return JSON.stringify({ ok: true, method: 'enter' });
})()"#
}

/// Gera a expressão JS que navega para uma página do dock da muse.ai
/// (`/`, `/feed`, `/ideas`, `/goals`, `/library/artifacts`).
/// Painéis (`panel:<aba>`) e Configurações (`settings:<seção>`) são passos
/// separados, feitos por `navigate` no worker. Qualquer outra rota é recusada
/// em vez de cair numa página "não encontrada" (`/crons`, `/approvals` e
/// `/connectors` não existem no site).
pub fn build_navigate_route_script(route: &str) -> String {
    let dock_selector = match route {
        "/" | "/chat" => Some(r#"[data-testid="hatch-nav-chat"]"#),
        "/feed" => Some(r#"[data-testid="hatch-nav-system-item-66656564"]"#),
        "/ideas" => Some(r#"[data-testid="hatch-nav-system-item-6964656173"]"#),
        "/goals" => Some(r#"[data-testid="hatch-nav-system-item-676f616c73"]"#),
        "/library" | "/library/artifacts" => {
            Some(r#"[data-testid="hatch-nav-system-item-6c696272617279"]"#)
        }
        _ => None,
    };
    let route_json = serde_json::to_string(route).unwrap_or_else(|_| "\"/\"".to_string());

    if let Some(sel) = dock_selector {
        let sel_json = serde_json::to_string(sel).unwrap_or_else(|_| "\"\"".to_string());
        return format!(
            r#"(() => {{
  const el = document.querySelector({sel_json});
  if (!el) return JSON.stringify({{ ok: false, route: {route_json}, reason: 'item do dock não encontrado' }});
  el.click();
  return JSON.stringify({{ ok: true, method: 'dock', route: {route_json} }});
}})()"#
        );
    }

    format!(
        r#"(() => JSON.stringify({{ ok: false, route: {route_json}, reason: 'rota não existe na muse.ai' }}))()"#
    )
}

/// Faz parse do JSON retornado por `build_dom_snapshot_script()`.
pub fn parse_live_snapshot(raw_json: &str) -> Result<MuseLiveSnapshot, String> {
    serde_json::from_str::<MuseLiveSnapshot>(raw_json)
        .map_err(|e| format!("Falha ao interpretar snapshot DOM: {}", e))
}

/// Faz parse de uma leitura das Configurações.
pub fn parse_settings_reading(raw_json: &str) -> Result<SettingsReading, String> {
    serde_json::from_str::<SettingsReading>(raw_json)
        .map_err(|e| format!("Falha ao interpretar leitura das Configurações: {}", e))
}

/// Hosts que podem ter abas na mesma porta de depuração que a muse.ai
/// (a própria muse.ai e o login da Meta).
const ALLOWED_HOST_SUFFIXES: [&str; 3] = ["muse.ai", "facebook.com", "meta.com"];

fn host_of(url: &str) -> String {
    let without_scheme = url.split("://").nth(1).unwrap_or(url);
    let host_port = without_scheme.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.rsplit('@').next().unwrap_or(host_port);
    host.split(':').next().unwrap_or("").to_lowercase()
}

fn is_allowed_page_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    if lower.is_empty()
        || lower.starts_with("about:")
        || lower.starts_with("edge://")
        || lower.starts_with("chrome://")
        || lower.starts_with("devtools://")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("extension://")
    {
        return true;
    }
    let host = host_of(url);
    ALLOWED_HOST_SUFFIXES
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{}", s)))
}

/// Hosts das abas (tipo `page`) que não são da muse.ai nem do login da Meta.
/// Qualquer programa local pode controlar essas abas pela porta de depuração.
pub fn foreign_page_hosts<'a>(pages: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    let mut hosts: Vec<String> = pages
        .into_iter()
        .filter(|(kind, url)| *kind == "page" && !is_allowed_page_url(url))
        .map(|(_, url)| host_of(url))
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

/// Inicia o worker assíncrono do Bridge CDP em uma thread Tokio dedicada.
pub fn spawn_bridge_worker(
    cmd_rx: mpsc::UnboundedReceiver<BridgeCommand>,
    evt_tx: mpsc::UnboundedSender<BridgeEvent>,
) {
    std::thread::Builder::new()
        .name("muse-cdp-bridge".to_string())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .worker_threads(2)
                .build()
            {
                Ok(rt) => rt,
                Err(err) => {
                    let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                        "Erro fatal ao iniciar runtime Tokio: {}",
                        err
                    )));
                    return;
                }
            };

            rt.block_on(run_bridge_loop(cmd_rx, evt_tx));
        })
        .ok();
}

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn run_bridge_loop(
    mut cmd_rx: mpsc::UnboundedReceiver<BridgeCommand>,
    evt_tx: mpsc::UnboundedSender<BridgeEvent>,
) {
    let mut active_ws: Option<WsStream> = None;
    let mut next_id: u64 = 1;
    let mut sync_interval = tokio::time::interval(Duration::from_secs(6));
    sync_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            Some(cmd) = cmd_rx.recv() => {
                match cmd {
                    BridgeCommand::LaunchDedicatedAppWindow { port } => {
                        let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
                            BridgeConnectionState::LaunchingBrowser
                        ));
                        match launch_edge_or_chrome_app(port) {
                            Ok(browser_name) => {
                                let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                                    "Janela do {} aberta na porta {}. Aguardando a muse.ai…",
                                    browser_name, port
                                )));
                                tokio::time::sleep(Duration::from_millis(1800)).await;
                                attempt_cdp_connect(port, &mut active_ws, &mut next_id, &evt_tx).await;
                                if let Some(ws) = active_ws.as_mut() {
                                    run_settings_sweep(ws, &mut next_id, &evt_tx).await;
                                }
                            }
                            Err(err) => {
                                let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
                                    BridgeConnectionState::Error(err.clone())
                                ));
                                let _ = evt_tx.send(BridgeEvent::BridgeLog(err));
                            }
                        }
                    }
                    BridgeCommand::ConnectExistingCdp { port } => {
                        attempt_cdp_connect(port, &mut active_ws, &mut next_id, &evt_tx).await;
                        if let Some(ws) = active_ws.as_mut() {
                            run_settings_sweep(ws, &mut next_id, &evt_tx).await;
                        }
                    }
                    BridgeCommand::Disconnect => {
                        active_ws = None;
                        let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
                            BridgeConnectionState::StandbyTelemetry
                        ));
                        let _ = evt_tx.send(BridgeEvent::BridgeLog(
                            "Sessão desconectada.".to_string()
                        ));
                    }
                    BridgeCommand::WakeCloudVm => {
                        if let Some(ws) = active_ws.as_mut() {
                            match eval_js_string(ws, &mut next_id, build_wake_vm_script(), EVAL_TIMEOUT_SHORT).await {
                                Ok(raw) => {
                                    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
                                    let ok = parsed.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                                    let status = parsed.get("status").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                                    let detail = parsed.get("detail").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    let _ = evt_tx.send(BridgeEvent::VmWakeResult { ok, status_code: status, detail });
                                }
                                Err(err) => {
                                    let _ = evt_tx.send(BridgeEvent::VmWakeResult {
                                        ok: false,
                                        status_code: 0,
                                        detail: err,
                                    });
                                }
                            }
                        } else {
                            let _ = evt_tx.send(BridgeEvent::BridgeLog(
                                "Entre na muse.ai antes de solicitar a ativação.".to_string()
                            ));
                        }
                    }
                    BridgeCommand::SendChatMessage { source, content,route } => {
                        let mut submitted = false;
                        if let Some(ws) = active_ws.as_mut() {
                            let guard=|script:String|match &route{
                                Some(path)=>format!("(location.origin==='https://muse.ai' && location.pathname==={}) ? {} : JSON.stringify({{ok:false}})",serde_json::to_string(path).unwrap(),script),
                                None=>script,
                            };
                            let script = guard(build_send_message_script(&content));
                            let filled = eval_js_string(ws, &mut next_id, &script, EVAL_TIMEOUT_SHORT).await;
                            if filled.as_deref().is_ok_and(composer_ok) {
                                tokio::time::sleep(Duration::from_millis(200)).await;
                                let result = eval_js_string(ws, &mut next_id, &guard(build_submit_message_script().into()), EVAL_TIMEOUT_SHORT).await;
                                submitted = result.as_deref().is_ok_and(composer_ok);
                            }
                        }
                        let _ = evt_tx.send(BridgeEvent::Submission { source, submitted });
                        if submitted {
                            if let Some(ws) = active_ws.as_mut() {
                                tokio::time::sleep(Duration::from_millis(600)).await;
                                sync_snapshot_from_ws(ws, &mut next_id, &evt_tx).await;
                            }
                        }
                    }
                    BridgeCommand::NavigateMuseRoute { route } => {
                        if let Some(ws) = active_ws.as_mut() {
                            match navigate(ws, &mut next_id, &route).await {
                                Ok(res) => {
                                    let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                                        "Navegação CDP -> {} ({})",
                                        route, res
                                    )));
                                    tokio::time::sleep(Duration::from_millis(1500)).await;
                                    sync_snapshot_from_ws(ws, &mut next_id, &evt_tx).await;
                                }
                                Err(err) => {
                                    let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                                        "Erro de navegação CDP: {}",
                                        err
                                    )));
                                }
                            }
                        } else if route.starts_with('/') {
                            let url = format!("https://muse.ai{}", route);
                            let _ = open::that(&url);
                            let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                                "Abrindo no navegador padrão: {}",
                                url
                            )));
                        } else {
                            let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                                "'{}' requer uma conexão com a muse.ai.",
                                route
                            )));
                        }
                    }
                    BridgeCommand::SyncNow => {
                        if let Some(ws) = active_ws.as_mut() {
                            sync_snapshot_from_ws(ws, &mut next_id, &evt_tx).await;
                        } else {
                            let _ = evt_tx.send(BridgeEvent::BridgeLog(
                                "Conecte a muse.ai para sincronizar.".to_string()
                            ));
                        }
                    }
                    BridgeCommand::RefreshSettings => {
                        if let Some(ws) = active_ws.as_mut() {
                            run_settings_sweep(ws, &mut next_id, &evt_tx).await;
                        } else {
                            let _ = evt_tx.send(BridgeEvent::BridgeLog(
                                "Conecte a janela da muse.ai para consultar a cota.".to_string()
                            ));
                        }
                    }
                }
            }
            _ = sync_interval.tick() => {
                if let Some(ws) = active_ws.as_mut() {
                    if !sync_snapshot_from_ws(ws, &mut next_id, &evt_tx).await {
                        active_ws = None;
                        let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
                            BridgeConnectionState::StandbyTelemetry
                        ));
                        let _ = evt_tx.send(BridgeEvent::BridgeLog(
                            "A janela da muse.ai foi fechada ou desconectada.".to_string()
                        ));
                    }
                }
            }
        }
    }
}

async fn attempt_cdp_connect(
    port: u16,
    active_ws: &mut Option<WsStream>,
    next_id: &mut u64,
    evt_tx: &mpsc::UnboundedSender<BridgeEvent>,
) {
    let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
        BridgeConnectionState::ConnectingCdp,
    ));

    let fail = |msg: String| {
        let _ = evt_tx.send(BridgeEvent::ConnectionStateChanged(
            BridgeConnectionState::Error(msg.clone()),
        ));
        let _ = evt_tx.send(BridgeEvent::BridgeLog(msg));
    };

    let list_url = format!("http://127.0.0.1:{}/json/list", port);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let targets: Vec<CdpTarget> = match client.get(&list_url).send().await {
        Ok(resp) => match resp.json::<Vec<CdpTarget>>().await {
            Ok(list) => list,
            Err(err) => {
                fail(format!("Falha ao ler JSON de {}: {}", list_url, err));
                return;
            }
        },
        Err(err) => {
            fail(format!(
                "Clique em Abrir muse.ai e tente novamente. A porta {} não respondeu ({}).",
                port, err
            ));
            return;
        }
    };

    // Trava de segurança: a porta de depuração dá controle total de todas as abas
    // do navegador a qualquer programa local. Só aceitamos conectar se ela tiver
    // apenas abas da muse.ai (e do login da Meta).
    let foreign = foreign_page_hosts(targets.iter().map(|t| (t.r#type.as_str(), t.url.as_str())));
    if !foreign.is_empty() {
        fail(format!(
            "A porta {port} expõe abas de outros sites ({}). Feche essas abas e use uma janela exclusiva da muse.ai para conectar com segurança.",
            foreign.len()
        ));
        return;
    }

    let target = targets.into_iter().find(|t| {
        t.r#type == "page"
            && host_of(&t.url).ends_with("muse.ai")
            && !t.web_socket_debugger_url.is_empty()
    });

    let Some(target) = target else {
        fail(format!(
            "Abra a muse.ai na janela dedicada da porta {} e tente novamente.",
            port
        ));
        return;
    };

    let ws_url = target.web_socket_debugger_url.clone();
    match tokio_tungstenite::connect_async(&ws_url).await {
        Ok((mut ws, _)) => {
            let _ = evt_tx.send(BridgeEvent::BridgeLog(
                "Janela da muse.ai conectada.".into(),
            ));
            sync_snapshot_from_ws(&mut ws, next_id, evt_tx).await;
            *active_ws = Some(ws);
        }
        Err(err) => {
            fail(format!(
                "Não foi possível conectar à janela. Verifique se ela continua aberta. {}",
                err
            ));
        }
    }
}

async fn sync_snapshot_from_ws(
    ws: &mut WsStream,
    next_id: &mut u64,
    evt_tx: &mpsc::UnboundedSender<BridgeEvent>,
) -> bool {
    match eval_js_string(
        ws,
        next_id,
        &build_dom_snapshot_script(),
        EVAL_TIMEOUT_SHORT,
    )
    .await
    {
        Ok(raw) => {
            match parse_live_snapshot(&raw) {
                Ok(snapshot) => {
                    let _ = evt_tx.send(BridgeEvent::DomSnapshotReceived(snapshot));
                }
                Err(err) => {
                    let _ = evt_tx.send(BridgeEvent::BridgeLog(err));
                }
            }
            true
        }
        Err(err) => {
            let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                "Não foi possível atualizar a conversa. {}",
                err
            )));
            false
        }
    }
}

async fn eval_json(
    ws: &mut WsStream,
    next_id: &mut u64,
    script: &str,
) -> Result<serde_json::Value, String> {
    let raw = eval_js_string(ws, next_id, script, EVAL_TIMEOUT_SHORT).await?;
    serde_json::from_str(&raw).map_err(|e| format!("Resposta inválida da página: {}", e))
}

/// Copia para `into` só os campos que vieram preenchidos em `from`.
fn merge_settings(into: &mut SettingsReading, from: SettingsReading) {
    if from.usage.is_some() {
        into.usage = from.usage;
    }
    if from.permissions.is_some() {
        into.permissions = from.permissions;
    }
    if from.devices.is_some() {
        into.devices = from.devices;
    }
    if from.channels.is_some() {
        into.channels = from.channels;
    }
    if from.credentials.is_some() {
        into.credentials = from.credentials;
    }
    if from.connectors.is_some() {
        into.connectors = from.connectors;
    }
}

/// Lê a seção aberta repetidamente até ela mostrar o que se espera (ou desistir).
async fn read_section_until(
    ws: &mut WsStream,
    next_id: &mut u64,
    connected_tab: bool,
    ready: impl Fn(&SettingsReading) -> bool,
) -> Result<Option<SettingsReading>, String> {
    let script = build_settings_read_script(connected_tab);
    for _ in 0..POLL_TRIES {
        let raw = eval_js_string(ws, next_id, &script, EVAL_TIMEOUT_SHORT).await?;
        if let Ok(r) = parse_settings_reading(&raw) {
            if ready(&r) {
                return Ok(Some(r));
            }
        }
        tokio::time::sleep(POLL_STEP).await;
    }
    Ok(None)
}

/// Abre as Configurações da muse.ai, lê cada seção e fecha de novo se estava fechada.
/// Cada passo é um script instantâneo; as esperas ficam aqui no Rust.
async fn settings_sweep(ws: &mut WsStream, next_id: &mut u64) -> Result<SettingsReading, String> {
    let mut result = SettingsReading {
        page: "varredura".to_string(),
        ..Default::default()
    };

    let opened = eval_json(ws, next_id, &build_settings_open_script()).await?;
    if let Some(reason) = opened.get("skipped").and_then(|v| v.as_str()) {
        result.skipped = Some(reason.to_string());
        return Ok(result);
    }
    let was_open = opened
        .get("was_open")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let is_open = read_section_until(ws, next_id, false, |r| !r.page.is_empty()).await?;
    if is_open.is_none() {
        result.skipped = Some("a janela de Configurações não abriu (Ctrl+,)".to_string());
        return Ok(result);
    }

    let sections: [(&str, fn(&SettingsReading) -> bool); 5] = [
        ("Geral", |r| {
            r.usage.as_ref().is_some_and(|u| u.plan_pct.is_some())
        }),
        ("Permissões", |r| r.permissions.is_some()),
        ("Dispositivos", |r| {
            r.devices.as_ref().is_some_and(|d| !d.is_empty())
        }),
        ("Canais de mensagens", |r| r.channels.is_some()),
        ("Armazenamento seguro", |r| r.credentials.is_some()),
    ];
    let mut missed = Vec::new();
    for (name, ready) in sections {
        let clicked = eval_json(ws, next_id, &build_settings_click_script(name)).await?;
        if clicked.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            missed.push(name);
            continue;
        }
        match read_section_until(ws, next_id, false, ready).await? {
            Some(r) => merge_settings(&mut result, r),
            None => missed.push(name),
        }
    }

    let clicked = eval_json(ws, next_id, &build_settings_click_script("Conectores")).await?;
    let mut connectors_ok = false;
    if clicked.get("ok").and_then(|v| v.as_bool()) == Some(true) {
        // A aba só aparece depois que a Muse termina de carregar os conectores.
        let script = build_settings_click_script("Conectado");
        let mut found = false;
        for _ in 0..POLL_TRIES {
            tokio::time::sleep(POLL_STEP).await;
            if eval_json(ws, next_id, &script).await?["ok"] == true {
                found = true;
                break;
            }
        }
        if found {
            if let Some(r) = read_section_until(ws, next_id, true, |r| {
                r.connectors.as_ref().is_some_and(|c| !c.is_empty())
            })
            .await?
            {
                merge_settings(&mut result, r);
                connectors_ok = true;
            }
        }
    }
    if !connectors_ok {
        missed.push("Conectores");
    }

    let _ = eval_json(ws, next_id, &build_settings_click_script("Geral")).await;
    if !was_open {
        let _ = eval_js_string(
            ws,
            next_id,
            &build_settings_close_script(),
            EVAL_TIMEOUT_SHORT,
        )
        .await;
    }
    if !missed.is_empty() {
        result.skipped = Some(format!("seções não lidas: {}", missed.join(", ")));
    }
    Ok(result)
}

async fn run_settings_sweep(
    ws: &mut WsStream,
    next_id: &mut u64,
    evt_tx: &mpsc::UnboundedSender<BridgeEvent>,
) {
    let _ = evt_tx.send(BridgeEvent::BridgeLog(
        "Lendo Configurações da muse.ai (cota, permissões, dispositivos, canais, cofre, conectores)...".to_string(),
    ));
    match settings_sweep(ws, next_id).await {
        Ok(reading) => {
            let _ = evt_tx.send(BridgeEvent::SettingsRead(reading));
        }
        Err(err) => {
            let _ = evt_tx.send(BridgeEvent::BridgeLog(format!(
                "Erro ao ler Configurações: {}",
                err
            )));
        }
    }
}

/// Navega na muse.ai. Páginas do dock são um clique; `panel:<aba>` volta para a
/// conversa e abre a aba do painel; `settings:<seção>` abre as Configurações na seção.
async fn navigate(ws: &mut WsStream, next_id: &mut u64, route: &str) -> Result<String, String> {
    if let Some(tab) = route.strip_prefix("panel:") {
        let ensured = eval_json(ws, next_id, build_ensure_chat_script()).await?;
        if ensured.get("clicked").and_then(|v| v.as_bool()) == Some(true) {
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
        let script = build_panel_tab_script(tab);
        return eval_js_string(ws, next_id, &script, EVAL_TIMEOUT_SHORT).await;
    }
    if let Some(section) = route.strip_prefix("settings:") {
        let opened = eval_json(ws, next_id, &build_settings_open_script()).await?;
        if let Some(reason) = opened.get("skipped").and_then(|v| v.as_str()) {
            return Ok(format!("não aberto: {}", reason));
        }
        if read_section_until(ws, next_id, false, |r| !r.page.is_empty())
            .await?
            .is_none()
        {
            return Ok("Configurações não abriu".to_string());
        }
        let script = build_settings_click_script(section);
        return eval_js_string(ws, next_id, &script, EVAL_TIMEOUT_SHORT).await;
    }
    let script = build_navigate_route_script(route);
    eval_js_string(ws, next_id, &script, EVAL_TIMEOUT_SHORT).await
}

async fn eval_js_string(
    ws: &mut WsStream,
    next_id: &mut u64,
    expression: &str,
    timeout: Duration,
) -> Result<String, String> {
    let id = *next_id;
    *next_id += 1;

    let payload = build_runtime_evaluate_payload(id, expression);
    ws.send(Message::Text(payload.to_string().into()))
        .await
        .map_err(|e| format!("Falha ao enviar comando CDP: {}", e))?;

    let read_res = tokio::time::timeout(timeout, async {
        while let Some(frame) = ws.next().await {
            let msg = frame.map_err(|e| format!("Erro no stream WebSocket CDP: {}", e))?;
            if let Message::Text(txt) = msg {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                    if val.get("id").and_then(|v| v.as_u64()) == Some(id) {
                        if let Some(err) = val.get("error") {
                            return Err(format!("Erro CDP: {}", err));
                        }
                        if let Some(exc) = val.pointer("/result/exceptionDetails") {
                            return Err(format!("Exceção JS: {}", exc));
                        }
                        let result_str = val
                            .pointer("/result/result/value")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        return Ok(result_str);
                    }
                }
            }
        }
        Err("Conexão WebSocket CDP encerrada pelo navegador.".to_string())
    })
    .await;

    match read_res {
        Ok(inner) => inner,
        Err(_) => Err("Timeout aguardando resposta CDP Runtime.evaluate".to_string()),
    }
}

fn find_chromium_binary() -> Option<(&'static str, PathBuf)> {
    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let candidates = [
        (
            "Microsoft Edge",
            PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        ),
        (
            "Microsoft Edge",
            PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        ),
        (
            "Google Chrome",
            PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
        ),
        (
            "Google Chrome",
            PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
        ),
        (
            "Google Chrome",
            PathBuf::from(&local_app_data).join(r"Google\Chrome\Application\chrome.exe"),
        ),
    ];

    candidates.into_iter().find(|(_, path)| path.exists())
}

fn launch_edge_or_chrome_app(port: u16) -> Result<&'static str, String> {
    let Some((name, bin_path)) = find_chromium_binary() else {
        return Err(
            "Microsoft Edge ou Google Chrome não encontrados nos caminhos padrão do Windows."
                .to_string(),
        );
    };

    let base_dir = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let profile_dir = base_dir.join("MuseNexus").join("BrowserProfile");
    let _ = std::fs::create_dir_all(&profile_dir);

    Command::new(bin_path)
        .arg("--app=https://muse.ai/")
        .arg(format!("--remote-debugging-port={}", port))
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .spawn()
        .map_err(|e| format!("Falha ao iniciar {}: {}", name, e))?;

    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submission_requires_explicit_success() {
        assert!(composer_ok(r#"{"ok": true}"#));
        assert!(!composer_ok(r#"{"ok":false,"detail":{"ok":true}}"#));
        assert!(!composer_ok("sem retorno"));
    }

    #[test]
    fn parses_live_snapshot_from_dom_script() {
        let raw = r#"{
            "url": "https://muse.ai/",
            "title": "Conversa — Jane",
            "is_logged_in": true,
            "agent_name": "Jane",
            "agent_status": "Conectado",
            "unread_activity_badge": true,
            "messages": [
                { "id": "m-100", "role": "assistant", "text": "Pronto." }
            ],
            "toast_notifications": [],
            "scheduled_tasks_total": 27,
            "scheduled_tasks": [
                { "title": "Vigia", "next_run": "em 3 min", "schedule": "A cada 30 minutos · Tarefa de token de alto uso" }
            ],
            "soul_updated": null,
            "memory_updated": "12.09.26",
            "goals": null,
            "feed": null,
            "settings": null
        }"#;

        let snap = parse_live_snapshot(raw).expect("snapshot JSON válido deve ser interpretado");
        assert!(snap.is_logged_in);
        assert_eq!(snap.messages.len(), 1);
        assert_eq!(snap.scheduled_tasks_total, Some(27));
        assert_eq!(snap.memory_updated.as_deref(), Some("12.09.26"));
        assert!(snap.goals.is_none());
    }

    #[test]
    fn parses_settings_sweep_result() {
        let raw = r#"{
            "page": "varredura",
            "usage": {
                "plan_label": "Plano gratuito", "plan_pct": 100,
                "plan_reset": "O limite semanal é redefinido em 10 de dez",
                "bonus_pct": 1, "bonus_detail": "1% usados (restam 2,9 bi tokens)",
                "bonus_expiry": "Nunca expira"
            },
            "permissions": { "connectors": 25, "sites": 17, "spaces": 2, "scheduled_tasks": 25, "direct_network_protocols": 8 },
            "devices": [ { "name": "Dispositivo de exemplo", "detail": "Dispositivo simulado" } ],
            "channels": [ { "name": "WhatsApp", "connected": true } ],
            "credentials": [ { "domain": "acesso.example", "account_mask": "conta fictícia" } ],
            "connectors": [ { "name": "GitHub", "connected": true } ]
        }"#;
        let r = parse_settings_reading(raw).unwrap();
        let u = r.usage.unwrap();
        assert_eq!(u.plan_pct, Some(100.0));
        assert_eq!(u.bonus_pct, Some(1.0));
        assert_eq!(r.permissions.unwrap().connectors, Some(25));
        assert_eq!(r.connectors.unwrap().len(), 1);

        let skipped = parse_settings_reading(r#"{"skipped":"você está digitando"}"#).unwrap();
        assert!(skipped.usage.is_none());
        assert!(skipped.skipped.is_some());
    }

    #[test]
    fn security_guard_flags_foreign_tabs() {
        let pages = [
            ("page", "https://muse.ai/thread/abc"),
            ("page", "https://www.facebook.com/login"),
            ("page", "edge://newtab/"),
            ("page", "https://contas.example/#view/x"),
            ("page", "https://admin.example/exchange"),
            ("page", "https://contas.example/other"),
            ("iframe", "https://login.example/x"),
            ("service_worker", "chrome-extension://abc/bg.js"),
            ("page", "https://notmuse.ai.exemplo.test/"),
        ];
        let hosts = foreign_page_hosts(pages.iter().copied());
        assert_eq!(
            hosts,
            vec![
                "admin.example".to_string(),
                "contas.example".to_string(),
                "notmuse.ai.exemplo.test".to_string(),
            ]
        );

        let only_muse = [("page", "https://muse.ai/"), ("page", "about:blank")];
        assert!(foreign_page_hosts(only_muse.iter().copied()).is_empty());
    }

    #[test]
    fn navigation_never_targets_nonexistent_routes() {
        for bad in ["/crons", "/approvals", "/connectors"] {
            let s = build_navigate_route_script(bad);
            assert!(
                s.contains("rota não existe"),
                "{} deveria ser recusada",
                bad
            );
            assert!(!s.contains("location.assign"));
        }
        assert!(build_navigate_route_script("/goals").contains("hatch-nav-system-item-676f616c73"));
        assert!(build_panel_tab_script("Aprovações").contains("Aprovações"));
        assert!(build_settings_click_script("Conectores").contains("Conectores"));
    }

    #[test]
    fn step_scripts_never_use_timers() {
        // Em janela escondida o navegador segura timers do JS; as esperas ficam no Rust.
        for s in [
            build_dom_snapshot_script(),
            build_settings_open_script(),
            build_settings_click_script("Geral"),
            build_settings_read_script(true),
            build_settings_close_script(),
            build_ensure_chat_script().to_string(),
            build_panel_tab_script("Atividade"),
            build_navigate_route_script("/feed"),
            build_send_message_script("oi"),
            build_submit_message_script().to_string(),
        ] {
            assert!(
                !s.contains("setTimeout"),
                "script com timer: {}",
                &s[..80.min(s.len())]
            );
            assert!(
                !s.contains("await "),
                "script assíncrono: {}",
                &s[..80.min(s.len())]
            );
        }
    }

    #[test]
    fn merge_keeps_only_filled_fields() {
        let mut acc = SettingsReading::default();
        merge_settings(
            &mut acc,
            SettingsReading {
                permissions: Some(Default::default()),
                ..Default::default()
            },
        );
        merge_settings(&mut acc, SettingsReading::default());
        assert!(acc.permissions.is_some());
        assert!(acc.usage.is_none());
    }

    /// Teste ao vivo contra uma aba da muse.ai já aberta numa porta CDP:
    /// `MUSE_LIVE_PORT=9229 cargo test live_ -- --ignored --nocapture`
    /// Só imprime contagens e números de cota (nada de conteúdo pessoal).
    async fn live_ws() -> WsStream {
        let port = std::env::var("MUSE_LIVE_PORT").expect("defina MUSE_LIVE_PORT");
        let list: Vec<CdpTarget> = reqwest::get(format!("http://127.0.0.1:{}/json/list", port))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let t = list
            .into_iter()
            .find(|t| t.r#type == "page" && host_of(&t.url).ends_with("muse.ai"))
            .expect("sem aba muse.ai");
        tokio_tungstenite::connect_async(&t.web_socket_debugger_url)
            .await
            .unwrap()
            .0
    }

    #[tokio::test]
    #[ignore]
    async fn live_settings_sweep() {
        let mut ws = live_ws().await;
        let mut id = 1;
        let started = std::time::Instant::now();
        let r = settings_sweep(&mut ws, &mut id)
            .await
            .expect("varredura falhou");
        println!("tempo: {:?}", started.elapsed());
        println!("skipped: {:?}", r.skipped);
        println!("usage: {:?}", r.usage);
        println!("permissions: {:?}", r.permissions);
        println!("devices: {:?}", r.devices.as_ref().map(|v| v.len()));
        println!(
            "channels: {:?}",
            r.channels
                .as_ref()
                .map(|v| v.iter().map(|c| c.name.clone()).collect::<Vec<_>>())
        );
        println!("credentials: {:?}", r.credentials.as_ref().map(|v| v.len()));
        println!("connectors: {:?}", r.connectors.as_ref().map(|v| v.len()));
        let open = eval_js_string(
            &mut ws,
            &mut id,
            &build_settings_read_script(false),
            EVAL_TIMEOUT_SHORT,
        )
        .await
        .unwrap();
        println!("depois: {}", open);
        assert!(r.usage.is_some());
    }

    #[tokio::test]
    #[ignore]
    async fn live_snapshot_and_panel() {
        let mut ws = live_ws().await;
        let mut id = 1;
        let res = navigate(&mut ws, &mut id, "panel:Atividade").await.unwrap();
        println!("navegação: {}", res);
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let raw = eval_js_string(
            &mut ws,
            &mut id,
            &build_dom_snapshot_script(),
            EVAL_TIMEOUT_SHORT,
        )
        .await
        .unwrap();
        let snap = parse_live_snapshot(&raw).unwrap();
        println!(
            "logado={} agente='{}' status='{}' msgs={} tarefas={:?} visiveis={} soul={:?} mem={:?}",
            snap.is_logged_in,
            snap.agent_name,
            snap.agent_status,
            snap.messages.len(),
            snap.scheduled_tasks_total,
            snap.scheduled_tasks.len(),
            snap.soul_updated,
            snap.memory_updated
        );
        for t in &snap.scheduled_tasks {
            println!("  tarefa: {} | {} | {}", t.title, t.next_run, t.schedule);
        }
    }

    #[tokio::test]
    #[ignore]
    async fn live_guard() {
        let port: u16 = std::env::var("MUSE_LIVE_PORT").unwrap().parse().unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut ws = None;
        let mut id = 1;
        attempt_cdp_connect(port, &mut ws, &mut id, &tx).await;
        while let Ok(evt) = rx.try_recv() {
            match evt {
                BridgeEvent::ConnectionStateChanged(s) => println!("estado: {:?}", s),
                BridgeEvent::BridgeLog(l) => println!("log: {}", l),
                _ => {}
            }
        }
        println!("conectou: {}", ws.is_some());
    }

    /// Exporta os scripts JS para conferência manual no navegador:
    /// `MUSE_DUMP_DIR=<pasta> cargo test dump_scripts -- --ignored`
    #[test]
    #[ignore]
    fn dump_scripts() {
        let dir = std::env::var("MUSE_DUMP_DIR").expect("defina MUSE_DUMP_DIR");
        let dir = std::path::Path::new(&dir);
        std::fs::write(dir.join("snapshot.js"), build_dom_snapshot_script()).unwrap();
        let steps = [
            ("s1_open.js", build_settings_open_script()),
            ("s2_click_geral.js", build_settings_click_script("Geral")),
            ("s3_read.js", build_settings_read_script(false)),
            (
                "s4_click_conectores.js",
                build_settings_click_script("Conectores"),
            ),
            (
                "s5_click_conectado.js",
                build_settings_click_script("Conectado"),
            ),
            ("s6_read_conectado.js", build_settings_read_script(true)),
            ("s7_close.js", build_settings_close_script()),
            ("panel_atividade.js", build_panel_tab_script("Atividade")),
        ];
        for (name, body) in steps {
            std::fs::write(dir.join(name), body).unwrap();
        }
    }

    #[test]
    fn generates_cdp_runtime_evaluate_payloads() {
        let wake_payload = build_runtime_evaluate_payload(7, build_wake_vm_script());
        assert_eq!(wake_payload["id"], 7);
        assert_eq!(wake_payload["method"], "Runtime.evaluate");
        assert_eq!(wake_payload["params"]["awaitPromise"], true);

        let dom_script = build_dom_snapshot_script();
        assert!(dom_script.contains(r#"[data-message-item="true"]"#));
        assert!(dom_script.contains(r#"section[aria-label^="Notifications"]"#));

        let send_script = build_send_message_script("Olá \"Jane\"");
        assert!(send_script.contains(r#"textarea[aria-label="Mensagem"]"#));
        assert!(send_script.contains(r#"Olá \"Jane\""#));
    }
}
