use chrono::Local;
use serde::{Deserialize, Serialize};

/// Estado operacional atual da agente, inferido do painel de status da muse.ai.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgentRuntimeState {
    Processing,
    Idle,
    SentinelAlert,
    Sleeping,
}

/// Um valor lido da muse.ai junto com a hora em que foi lido.
/// Ausência (`None` no estado) significa "ainda não lido" — nunca um valor inventado.
#[derive(Debug, Clone)]
pub struct Live<T> {
    pub value: T,
    pub read_at: String,
}

impl<T> Live<T> {
    pub fn now(value: T) -> Self {
        Self {
            value,
            read_at: Local::now().format("%H:%M:%S").to_string(),
        }
    }
}

/// Identidade da agente. Só o que a página mostra de fato.
#[derive(Debug, Clone)]
pub struct AgentIdentity {
    pub name: String,
    pub status_text: String,
    pub runtime_state: AgentRuntimeState,
    /// `Some(true)` só depois de um wake com resposta HTTP de sucesso.
    pub vm_awake: Option<bool>,
    /// Resultado do último pedido de wake disparado pelo app.
    pub last_vm_wake: Option<String>,
    pub soul_updated: Option<String>,
    pub memory_updated: Option<String>,
}

/// Papel do autor em uma mensagem de chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

/// Cartão de ferramenta embutido no stream do chat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddedToolCard {
    pub tool_name: String,
    pub title: String,
    pub detail: String,
    pub action_label: String,
    pub target_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: MessageRole,
    pub author: String,
    pub timestamp: String,
    pub content: String,
    pub tool_card: Option<EmbeddedToolCard>,
}

/// Conversa espelhada. `kind` guarda o caminho da conversa aberta na muse.ai.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatThread {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub unread: bool,
    pub messages: Vec<ChatMessage>,
}

/// Periodicidade inferida do texto de agenda da tarefa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskCadence {
    Interval,
    Daily,
    Weekly,
    Monthly,
    Other,
}

impl TaskCadence {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Interval => "Intervalo",
            Self::Daily => "Diária",
            Self::Weekly => "Semanal",
            Self::Monthly => "Mensal",
            Self::Other => "Outra",
        }
    }

    /// Infere a periodicidade a partir do texto mostrado pela muse.ai
    /// (ex.: "A cada 30 minutos", "Diariamente", "Semanalmente nos(as) seg., ...").
    pub fn infer(schedule: &str) -> Self {
        let s = schedule.to_lowercase();
        if s.contains("a cada") {
            Self::Interval
        } else if s.contains("diariamente") || s.contains("todos os dias") {
            Self::Daily
        } else if s.contains("semanal") {
            Self::Weekly
        } else if s.contains("mensal") {
            Self::Monthly
        } else {
            Self::Other
        }
    }
}

/// Tarefa programada como aparece no painel Atividade da muse.ai.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTask {
    pub title: String,
    pub next_run: String,
    pub schedule: String,
    pub cadence: TaskCadence,
    pub high_token_usage: bool,
}

impl From<LiveTask> for ScheduledTask {
    fn from(t: LiveTask) -> Self {
        Self {
            cadence: TaskCadence::infer(&t.schedule),
            high_token_usage: t.schedule.to_lowercase().contains("alto uso"),
            title: t.title,
            next_run: t.next_run,
            schedule: t.schedule,
        }
    }
}

/// Contagem total + tarefas visíveis no painel (a muse.ai mostra só as próximas).
#[derive(Debug, Clone)]
pub struct TasksReading {
    pub total: u32,
    pub visible: Vec<ScheduledTask>,
}

/// Meta em acompanhamento (`/goals`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentGoal {
    pub title: String,
    pub detail: String,
}

/// Card do Feed (`/feed`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProactiveItem {
    pub title: String,
    pub summary: String,
}

/// Senha guardada no Armazenamento seguro (a muse.ai já mostra a conta mascarada).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedCredentialDomain {
    pub domain: String,
    pub account_mask: String,
}

/// Contadores de `Configurações -> Permissões`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PermissionCounters {
    pub connectors: Option<u32>,
    pub sites: Option<u32>,
    pub spaces: Option<u32>,
    pub scheduled_tasks: Option<u32>,
    pub direct_network_protocols: Option<u32>,
}

/// Conector listado em `Configurações -> Conectores`.
/// `connected` = a muse.ai mostra "Ver" (já ligado) em vez de "Conectar".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectorInfo {
    pub name: String,
    pub connected: bool,
}

/// Dispositivo em `Configurações -> Dispositivos`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectedDevice {
    pub name: String,
    pub detail: String,
}

/// Canal em `Configurações -> Canais de mensagens`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MessagingChannel {
    pub name: String,
    pub connected: bool,
}

/// Utilização lida em `Configurações -> Geral`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageReading {
    /// Rótulo do plano (ex.: "Plano gratuito").
    pub plan_label: String,
    /// Percentual do limite semanal usado (0–100).
    pub plan_pct: Option<f32>,
    /// Texto de renovação (ex.: "O limite semanal é redefinido em 10 de dez").
    pub plan_reset: String,
    /// Percentual dos tokens adicionais usado (0–100).
    pub bonus_pct: Option<f32>,
    /// Ex.: "1% usados (restam 2,9 bi tokens)".
    pub bonus_detail: String,
    /// Ex.: "Nunca expira".
    pub bonus_expiry: String,
}

/// Leitura da janela de Configurações da muse.ai. Cada campo só vem preenchido
/// quando a seção correspondente foi de fato lida.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsReading {
    pub page: String,
    pub usage: Option<UsageReading>,
    pub permissions: Option<PermissionCounters>,
    pub devices: Option<Vec<ConnectedDevice>>,
    pub channels: Option<Vec<MessagingChannel>>,
    pub credentials: Option<Vec<SavedCredentialDomain>>,
    pub connectors: Option<Vec<ConnectorInfo>>,
    /// Motivo quando a leitura completa não foi feita (ex.: usuário digitando).
    pub skipped: Option<String>,
}

/// Severidade de notificação capturada para HUD e Windows Toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationSeverity {
    Info,
    Activity,
    CronCompleted,
    SentinelAlert,
}

impl NotificationSeverity {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Info => "Informação",
            Self::Activity => "Atividade",
            Self::CronCompleted => "Tarefa concluída",
            Self::SentinelAlert => "Pedido de aprovação",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MuseNotification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub severity: NotificationSeverity,
    pub source_route: String,
    pub timestamp: String,
    pub read: bool,
    pub toasted_to_os: bool,
}

/// Estado da conexão do Bridge CDP com a sessão web `https://muse.ai/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeConnectionState {
    StandbyTelemetry,
    LaunchingBrowser,
    ConnectingCdp,
    AuthenticatedLive { target_title: String },
    LoginRequired { page_title: String },
    Error(String),
}

impl BridgeConnectionState {
    pub fn badge_text(&self) -> &str {
        match self {
            Self::StandbyTelemetry => "Desconectado",
            Self::LaunchingBrowser => "Abrindo janela…",
            Self::ConnectingCdp => "Conectando…",
            Self::AuthenticatedLive { .. } => "Conectado",
            Self::LoginRequired { .. } => "Entre na muse.ai",
            Self::Error(_) => "Falha na conexão",
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(self, Self::AuthenticatedLive { .. })
    }
}

/// Tarefa como o script DOM a devolve.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveTask {
    pub title: String,
    pub next_run: String,
    pub schedule: String,
}

/// Snapshot extraído via script DOM somente leitura no navegador autenticado.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MuseLiveSnapshot {
    pub url: String,
    pub title: String,
    pub trace_policy: String,
    pub is_logged_in: bool,
    pub agent_name: String,
    pub agent_status: String,
    pub unread_activity_badge: bool,
    pub messages: Vec<LiveDomMessage>,
    pub toast_notifications: Vec<String>,
    /// `Some` só quando o painel Atividade está visível.
    pub scheduled_tasks_total: Option<u32>,
    pub scheduled_tasks: Vec<LiveTask>,
    /// `Some` só quando a aba Identidade está visível.
    pub soul_updated: Option<String>,
    pub memory_updated: Option<String>,
    /// `Some` só quando a página `/goals` está aberta.
    pub goals: Option<Vec<AgentGoal>>,
    /// `Some` só quando a página `/feed` está aberta.
    pub feed: Option<Vec<ProactiveItem>>,
    /// `Some` só quando a janela de Configurações está aberta.
    pub settings: Option<SettingsReading>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveDomMessage {
    pub id: String,
    pub role: String,
    pub text: String,
}

/// Estado agregado da aplicação **MUSE AI Interface**.
/// Tudo que vem da muse.ai começa vazio (`None`) e só é preenchido por leitura real.
pub struct MuseWorkspaceState {
    pub identity: AgentIdentity,
    pub threads: Vec<ChatThread>,
    pub active_thread_idx: usize,
    pub unread_activity: bool,
    pub usage: Option<Live<UsageReading>>,
    pub scheduled_tasks: Option<Live<TasksReading>>,
    pub goals: Option<Live<Vec<AgentGoal>>>,
    pub feed: Option<Live<Vec<ProactiveItem>>>,
    pub permissions: Option<Live<PermissionCounters>>,
    pub credentials: Option<Live<Vec<SavedCredentialDomain>>>,
    pub connectors: Option<Live<Vec<ConnectorInfo>>>,
    pub devices: Option<Live<Vec<ConnectedDevice>>>,
    pub channels: Option<Live<Vec<MessagingChannel>>>,
    pub notifications: Vec<MuseNotification>,
    pub bridge_state: BridgeConnectionState,
    pub bridge_logs: Vec<String>,
    pub cdp_port: u16,
    pub windows_toast_enabled: bool,
    pub toast_only_critical: bool,
}

/// Texto padrão para quando um dado ainda não foi lido da muse.ai.
pub const NOT_READ: &str = "sem leitura";

impl MuseWorkspaceState {
    /// Estado inicial vazio: nenhum dado da muse.ai é assumido antes de ser lido.
    pub fn new_empty() -> Self {
        Self {
            identity: AgentIdentity {
                name: "Agente".to_string(),
                status_text: NOT_READ.to_string(),
                runtime_state: AgentRuntimeState::Sleeping,
                vm_awake: None,
                last_vm_wake: None,
                soul_updated: None,
                memory_updated: None,
            },
            threads: vec![ChatThread {
                id: "current".to_string(),
                title: "Conversa aberta na muse.ai".to_string(),
                kind: String::new(),
                unread: false,
                messages: Vec::new(),
            }],
            active_thread_idx: 0,
            unread_activity: false,
            usage: None,
            scheduled_tasks: None,
            goals: None,
            feed: None,
            permissions: None,
            credentials: None,
            connectors: None,
            devices: None,
            channels: None,
            notifications: Vec::new(),
            bridge_state: BridgeConnectionState::StandbyTelemetry,
            bridge_logs: vec![
                "Abra a muse.ai em uma janela dedicada ou explore a demonstração.".to_string(),
            ],
            cdp_port: 9229,
            windows_toast_enabled: true,
            toast_only_critical: false,
        }
    }

    pub fn unread_notifications_count(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
    }

    /// Conectores ligados, se a lista já foi lida.
    pub fn connected_connectors_count(&self) -> Option<usize> {
        self.connectors
            .as_ref()
            .map(|c| c.value.iter().filter(|c| c.connected).count())
    }

    pub fn push_log(&mut self, msg: impl Into<String>) {
        let ts = Local::now().format("%H:%M:%S").to_string();
        self.push_log_at(&ts, msg);
    }

    pub fn push_log_at(&mut self, ts: &str, msg: impl Into<String>) {
        self.bridge_logs.push(format!("[{}] {}", ts, msg.into()));
        if self.bridge_logs.len() > 200 {
            let drain = self.bridge_logs.len() - 200;
            self.bridge_logs.drain(0..drain);
        }
    }

    pub fn push_notification(
        &mut self,
        title: impl Into<String>,
        body: impl Into<String>,
        severity: NotificationSeverity,
        source_route: impl Into<String>,
        toasted_to_os: bool,
    ) {
        let ts = Local::now().format("%H:%M:%S").to_string();
        let id = format!("notif-{}", self.notifications.len() + 1);
        self.notifications.insert(
            0,
            MuseNotification {
                id,
                title: title.into(),
                body: body.into(),
                severity,
                source_route: source_route.into(),
                timestamp: ts,
                read: false,
                toasted_to_os,
            },
        );
    }

    /// Aplica uma leitura da janela de Configurações. Só substitui o que veio preenchido.
    pub fn apply_settings(&mut self, s: SettingsReading) {
        if let Some(reason) = &s.skipped {
            self.push_log(format!("Leitura de Configurações não feita: {}", reason));
        }
        if let Some(u) = s.usage {
            if u.plan_pct.is_some() || u.bonus_pct.is_some() {
                self.usage = Some(Live::now(u));
            }
        }
        if let Some(p) = s.permissions {
            self.permissions = Some(Live::now(p));
        }
        if let Some(d) = s.devices {
            self.devices = Some(Live::now(d));
        }
        if let Some(c) = s.channels {
            self.channels = Some(Live::now(c));
        }
        if let Some(c) = s.credentials {
            self.credentials = Some(Live::now(c));
        }
        if let Some(c) = s.connectors {
            if !c.is_empty() {
                self.connectors = Some(Live::now(c));
            }
        }
    }

    /// Aplica um snapshot capturado do navegador autenticado via CDP.
    /// Devolve alertas novos (título, corpo, crítico) para notificação.
    pub fn apply_live_snapshot(&mut self, snap: MuseLiveSnapshot) -> Vec<(String, String, bool)> {
        let mut alerts = Vec::new();

        if !snap.agent_name.is_empty() {
            self.identity.name = snap.agent_name;
        }
        if !snap.agent_status.is_empty() {
            self.identity.status_text = snap.agent_status.clone();
            self.identity.runtime_state =
                if snap.agent_status.to_lowercase().contains("processando") {
                    AgentRuntimeState::Processing
                } else {
                    AgentRuntimeState::Idle
                };
        }

        if snap.is_logged_in {
            let title = if snap.title.is_empty() {
                "muse.ai".to_string()
            } else {
                snap.title.clone()
            };
            self.bridge_state = BridgeConnectionState::AuthenticatedLive {
                target_title: title,
            };
        } else {
            self.bridge_state = BridgeConnectionState::LoginRequired {
                page_title: snap.title.clone(),
            };
        }

        self.unread_activity = snap.unread_activity_badge;

        // Mensagens: a muse.ai mostra só a conversa aberta. Ao trocar de conversa
        // (ou na primeira leitura), as mensagens já existentes viram a linha de base
        // e não geram alertas — só respostas novas depois disso notificam.
        let path = url_path(&snap.url);
        let is_chat_page = path == "/" || path.starts_with("/thread/");
        if is_chat_page && snap.is_logged_in {
            let agent_name = self.identity.name.clone();
            if let Some(thread) = self.threads.first_mut() {
                let first_read = thread.kind != path;
                if first_read {
                    thread.kind = path.clone();
                    thread.title = if snap.title.is_empty() {
                        "Conversa aberta".into()
                    } else {
                        snap.title.clone()
                    };
                    thread.messages.clear();
                }
                for dom_msg in snap.messages {
                    if dom_msg.id.is_empty() || dom_msg.text.trim().is_empty() {
                        continue;
                    }
                    if let Some(msg) = thread.messages.iter_mut().find(|m| m.id == dom_msg.id) {
                        msg.content = dom_msg.text;
                        continue;
                    }
                    let role = if dom_msg.role == "user" {
                        MessageRole::User
                    } else {
                        MessageRole::Assistant
                    };
                    let author = if role == MessageRole::User {
                        "Você".to_string()
                    } else {
                        agent_name.clone()
                    };
                    if role == MessageRole::Assistant && !first_read {
                        let preview: String = dom_msg.text.chars().take(120).collect();
                        alerts.push((format!("Nova resposta de {}", author), preview, false));
                    }
                    thread.messages.push(ChatMessage {
                        id: dom_msg.id,
                        role,
                        author,
                        timestamp: if first_read {
                            "antes".to_string()
                        } else {
                            Local::now().format("%H:%M").to_string()
                        },
                        content: dom_msg.text,
                        tool_card: None,
                    });
                }
            }
        }

        for toast_txt in snap.toast_notifications {
            let trimmed = toast_txt.trim();
            if trimmed.is_empty() {
                continue;
            }
            let already = self
                .notifications
                .iter()
                .any(|n| n.body == trimmed || n.title == trimmed);
            if !already {
                let lower = trimmed.to_lowercase();
                let critical = lower.contains("aprova") || lower.contains("permiss");
                alerts.push(("muse.ai".to_string(), trimmed.to_string(), critical));
            }
        }

        if let Some(total) = snap.scheduled_tasks_total {
            self.scheduled_tasks = Some(Live::now(TasksReading {
                total,
                visible: snap
                    .scheduled_tasks
                    .into_iter()
                    .map(ScheduledTask::from)
                    .collect(),
            }));
        }
        if snap.soul_updated.is_some() {
            self.identity.soul_updated = snap.soul_updated;
        }
        if snap.memory_updated.is_some() {
            self.identity.memory_updated = snap.memory_updated;
        }
        if let Some(goals) = snap.goals {
            self.goals = Some(Live::now(goals));
        }
        if let Some(feed) = snap.feed {
            self.feed = Some(Live::now(feed));
        }
        if let Some(settings) = snap.settings {
            self.apply_settings(settings);
        }

        alerts
    }
}

/// Extrai o caminho de uma URL (`https://muse.ai/thread/x?y` -> `/thread/x`).
pub fn url_path(url: &str) -> String {
    let without_scheme = url.split("://").nth(1).unwrap_or(url);
    let path = match without_scheme.find('/') {
        Some(i) => &without_scheme[i..],
        None => "/",
    };
    let path = path.split(['?', '#']).next().unwrap_or("/");
    if path.is_empty() {
        "/".to_string()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap_with(messages: Vec<(&str, &str, &str)>) -> MuseLiveSnapshot {
        MuseLiveSnapshot {
            url: "https://muse.ai/?utm=x".to_string(),
            title: "Conversa — Jane".to_string(),
            is_logged_in: true,
            agent_name: "Jane".to_string(),
            agent_status: "aguardando comando".to_string(),
            messages: messages
                .into_iter()
                .map(|(id, role, text)| LiveDomMessage {
                    id: id.to_string(),
                    role: role.to_string(),
                    text: text.to_string(),
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn empty_state_has_no_invented_data() {
        let state = MuseWorkspaceState::new_empty();
        assert!(state.usage.is_none());
        assert!(state.scheduled_tasks.is_none());
        assert!(state.goals.is_none());
        assert!(state.feed.is_none());
        assert!(state.permissions.is_none());
        assert!(state.credentials.is_none());
        assert!(state.connectors.is_none());
        assert!(state.devices.is_none());
        assert!(state.channels.is_none());
        assert!(state.notifications.is_empty());
        assert!(state.threads.iter().all(|t| t.messages.is_empty()));
        assert_eq!(state.identity.vm_awake, None);
        assert_eq!(state.connected_connectors_count(), None);
    }

    #[test]
    fn first_snapshot_is_baseline_and_later_replies_alert() {
        let mut state = MuseWorkspaceState::new_empty();
        let alerts = state.apply_live_snapshot(snap_with(vec![
            ("m1", "user", "oi"),
            ("m2", "assistant", "olá"),
        ]));
        assert!(
            alerts.is_empty(),
            "mensagens antigas não podem gerar alerta"
        );
        assert_eq!(state.threads[0].messages.len(), 2);
        assert_eq!(state.threads[0].kind, "/");

        let alerts = state.apply_live_snapshot(snap_with(vec![
            ("m1", "user", "oi"),
            ("m2", "assistant", "olá"),
            ("m3", "assistant", "resposta nova"),
        ]));
        assert_eq!(alerts.len(), 1);
        assert_eq!(state.threads[0].messages.len(), 3);
    }

    #[test]
    fn switching_thread_resets_baseline_without_alerts() {
        let mut state = MuseWorkspaceState::new_empty();
        state.apply_live_snapshot(snap_with(vec![("m1", "assistant", "a")]));
        let mut other = snap_with(vec![("t1", "assistant", "b"), ("t2", "assistant", "c")]);
        other.url = "https://muse.ai/thread/abc".to_string();
        let alerts = state.apply_live_snapshot(other);
        assert!(alerts.is_empty());
        assert_eq!(state.threads[0].kind, "/thread/abc");
        assert_eq!(state.threads[0].messages.len(), 2);
    }

    #[test]
    fn tasks_and_usage_are_read_from_snapshot() {
        let mut state = MuseWorkspaceState::new_empty();
        let mut snap = snap_with(vec![]);
        snap.scheduled_tasks_total = Some(27);
        snap.scheduled_tasks = vec![LiveTask {
            title: "Vigia".to_string(),
            next_run: "em 3 min".to_string(),
            schedule: "A cada 30 minutos · Tarefa de token de alto uso".to_string(),
        }];
        snap.settings = Some(SettingsReading {
            page: "Geral".to_string(),
            usage: Some(UsageReading {
                plan_label: "Plano gratuito".to_string(),
                plan_pct: Some(100.0),
                bonus_pct: Some(1.0),
                ..Default::default()
            }),
            ..Default::default()
        });
        state.apply_live_snapshot(snap);

        let tasks = &state.scheduled_tasks.as_ref().unwrap().value;
        assert_eq!(tasks.total, 27);
        assert_eq!(tasks.visible[0].cadence, TaskCadence::Interval);
        assert!(tasks.visible[0].high_token_usage);
        assert_eq!(state.usage.as_ref().unwrap().value.plan_pct, Some(100.0));
    }

    #[test]
    fn settings_without_numbers_do_not_overwrite_usage() {
        let mut state = MuseWorkspaceState::new_empty();
        state.apply_settings(SettingsReading {
            usage: Some(UsageReading::default()),
            ..Default::default()
        });
        assert!(state.usage.is_none());
    }

    #[test]
    fn cadence_inference() {
        assert_eq!(
            TaskCadence::infer("A cada 30 minutos"),
            TaskCadence::Interval
        );
        assert_eq!(TaskCadence::infer("Diariamente"), TaskCadence::Daily);
        assert_eq!(
            TaskCadence::infer("Semanalmente nos(as) seg., ter."),
            TaskCadence::Weekly
        );
        assert_eq!(TaskCadence::infer("Mensalmente"), TaskCadence::Monthly);
        assert_eq!(TaskCadence::infer("Uma vez"), TaskCadence::Other);
    }

    #[test]
    fn url_path_extraction() {
        assert_eq!(url_path("https://muse.ai/?x=1"), "/");
        assert_eq!(url_path("https://muse.ai"), "/");
        assert_eq!(url_path("https://muse.ai/thread/abc#m"), "/thread/abc");
        assert_eq!(url_path("https://muse.ai/goals"), "/goals");
    }
}
