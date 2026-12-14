#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod addon;
mod bestmind;
mod bridge;
mod demo;
mod globe;
mod domain;
#[cfg(test)]
mod interaction_tests;
mod nexo;
mod proof;
mod system;
mod ui;
mod vault;

use bridge::{spawn_bridge_worker, BridgeCommand, BridgeEvent};
use chrono::Local;
use domain::{MuseWorkspaceState, NotificationSeverity};
use eframe::egui;
use egui::{CornerRadius, Key, RichText, Stroke};
use std::time::Duration;
use system::dispatch_windows_toast;
use tokio::sync::mpsc;
use ui::hud_header::render_hud_header;
use ui::theme::{apply_egui_visuals, SciFiTheme};
use ui::views::{
    command_center::{render_command_center, CommandCenterUiState},
    connectors_matrix::{render_connectors_matrix, ConnectorsUiState},
    crons_and_goals::{render_crons_and_goals, CronsGoalsUiState},
    identity_and_vm::render_identity_and_vm,
    notifications_center::{render_notifications_center, NotificationsUiState},
    sentinel_approvals::render_sentinel_approvals,
};
use ui::{
    welcome::{self, Action},
    ActiveNavTab,
};

fn main() -> eframe::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--prova-visual") {
        return proof::run(
            std::env::args()
                .nth(2)
                .and_then(|n| n.parse().ok())
                .unwrap_or(1366),
        );
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/nexo.png")).expect("emblema PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(welcome::NAME)
            .with_icon(icon)
            .with_inner_size([1420.0, 860.0])
            .with_min_inner_size([820.0, 510.0]),
        ..Default::default()
    };

    eframe::run_native(
        welcome::NAME,
        options,
        Box::new(|cc| Ok(Box::new(MuseNexusApp::new(cc)))),
    )
}

struct DemoSession {
    previous: Box<MuseNexusApp>,
    commands: mpsc::UnboundedReceiver<BridgeCommand>,
}
struct MuseNexusApp {
    logo: egui::TextureHandle,
    splash_start: Option<f64>,
    demo: Option<DemoSession>,
    state: MuseWorkspaceState,
    theme: SciFiTheme,
    active_tab: ActiveNavTab,
    always_on_top: bool,
    palette_open: bool,
    palette_query: String,
    focus_palette: bool,
    cmd_tx: mpsc::UnboundedSender<BridgeCommand>,
    evt_rx: mpsc::UnboundedReceiver<BridgeEvent>,
    command_center_ui: CommandCenterUiState,
    crons_ui: CronsGoalsUiState,
    connectors_ui: ConnectorsUiState,
    notifications_ui: NotificationsUiState,
}

impl MuseNexusApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel();
        spawn_bridge_worker(cmd_rx, evt_tx);
        let mut app = Self::new_with_channels(&cc.egui_ctx, cmd_tx, evt_rx);
        app.command_center_ui.addon.init();
        if std::env::args_os().any(|arg| arg == "--nexo") {
            app.command_center_ui.addon.pet.open = true;
        }
        app.splash_start = Some(-1.);
        app
    }

    fn new_with_channels(
        ctx: &egui::Context,
        cmd_tx: mpsc::UnboundedSender<BridgeCommand>,
        evt_rx: mpsc::UnboundedReceiver<BridgeEvent>,
    ) -> Self {
        ui::theme::fonts(ctx);
        let theme = SciFiTheme::SentinelCyberCyan;
        apply_egui_visuals(ctx, &theme.palette());

        Self {
            logo: ui::theme::logo(ctx),
            splash_start: None,
            demo: None,
            state: MuseWorkspaceState::new_empty(),
            theme,
            active_tab: ActiveNavTab::Home,
            always_on_top: false,
            palette_open: false,
            palette_query: String::new(),
            focus_palette: false,
            cmd_tx,
            evt_rx,
            command_center_ui: CommandCenterUiState::default(),
            crons_ui: CronsGoalsUiState::default(),
            connectors_ui: ConnectorsUiState::default(),
            notifications_ui: NotificationsUiState::default(),
        }
    }

    // Swap the whole session so no draft, cached reading or command channel crosses modes.
    fn enter_demo(&mut self, ctx: &egui::Context) {
        if self.demo.is_some() {
            return;
        }
        let (tx, commands) = mpsc::unbounded_channel();
        let (_, rx) = mpsc::unbounded_channel();
        let mut sandbox = Self::new_with_channels(ctx, tx, rx);
        sandbox.state = demo::workspace();
        sandbox.active_tab = ActiveNavTab::CommandCenter;
        sandbox.theme = self.theme;
        // Suspende o NEXO da sessão real durante a demonstração isolada.
        #[cfg(windows)]
        self.command_center_ui.addon.pet.suspend();
        sandbox.always_on_top = self.always_on_top;
        let previous = Box::new(std::mem::replace(self, sandbox));
        self.demo = Some(DemoSession { previous, commands });
    }
    fn leave_demo(&mut self) {
        if let Some(session) = self.demo.take() {
            let mut previous = *session.previous;
            previous.theme = self.theme;
            previous.always_on_top = self.always_on_top;
            *self = previous;
        }
    }
    // Only clear a draft acknowledged by the browser, and never an edit made in flight.
    fn finish_submission(&mut self, source: bridge::Source, submitted: bool) {
        match source {
            bridge::Source::Composer | bridge::Source::Reviewed => {
                let ui = &mut self.command_center_ui;
                if !submitted && source == bridge::Source::Reviewed {
                    ui.addon.open = true;
                }
                if ui
                    .pending
                    .take()
                    .is_some_and(|draft| submitted && draft == ui.composer_text)
                {
                    ui.composer_text.clear();
                }
            }
            bridge::Source::Schedule => {
                let ui = &mut self.crons_ui;
                if ui.pending.take().is_some_and(|(name, when)| {
                    submitted && name == ui.new_title && when == ui.new_schedule
                }) {
                    ui.new_title.clear();
                    ui.new_schedule.clear();
                }
            }
            bridge::Source::RunTask => {}
        }
    }
    fn drain_bridge_events(&mut self) {
        if self.demo.is_some() {
            while let Some(cmd) = self
                .demo
                .as_mut()
                .and_then(|session| session.commands.try_recv().ok())
            {
                if let BridgeCommand::SendChatMessage { source, .. } = &cmd {
                    self.finish_submission(*source, true);
                }
                demo::handle(&mut self.state, cmd);
            }
            return;
        }
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                BridgeEvent::Submission { source, submitted } => {
                    self.finish_submission(source, submitted);
                    self.state.push_log(if submitted{"Pedido enviado à janela da muse.ai. Confira a conversa."}else{"Envio não confirmado. Confira a conversa e a conexão antes de tentar novamente."});
                }
                BridgeEvent::ConnectionStateChanged(new_state) => {
                    if !new_state.is_live() {
                        let ui = &mut self.command_center_ui;
                        ui.addon.on_route(String::new(), &mut ui.composer_text);
                    }
                    self.state.bridge_state = new_state;
                }
                BridgeEvent::DomSnapshotReceived(snap) => {
                    let path = domain::url_path(&snap.url);
                    let ui = &mut self.command_center_ui;
                    let route =
                        if snap.is_logged_in && (path == "/" || path.starts_with("/thread/")) {
                            path
                        } else {
                            String::new()
                        };
                    ui.addon.on_route(route, &mut ui.composer_text);
                    let alerts = self.state.apply_live_snapshot(snap);
                    ui.addon.vault.capture(&self.state);
                    if !alerts.is_empty() {
                        ui.addon.flash(nexo::Mood::Happy);
                    }
                    for (title, body, critical) in alerts {
                        let should_toast = self.state.windows_toast_enabled
                            && (!self.state.toast_only_critical || critical);
                        let toasted = if should_toast {
                            dispatch_windows_toast(&title, &body, critical).is_ok()
                        } else {
                            false
                        };
                        let sev = if critical {
                            NotificationSeverity::SentinelAlert
                        } else {
                            NotificationSeverity::Activity
                        };
                        self.state.push_notification(title, body, sev, "/", toasted);
                    }
                }
                BridgeEvent::VmWakeResult {
                    ok,
                    status_code,
                    detail,
                } => {
                    if ok {
                        self.state.identity.vm_awake = Some(true);
                    }
                    self.state.identity.last_vm_wake = Some(format!(
                        "{} · HTTP {}",
                        Local::now().format("%H:%M:%S"),
                        status_code
                    ));
                    self.state.push_log(format!(
                        "POST /api/hatch/vm/wake -> HTTP {} (ok={}): {}",
                        status_code, ok, detail
                    ));
                    if ok {
                        self.state.push_notification(
                            "Ativação solicitada",
                            "A máquina do agente aceitou o pedido de ativação.",
                            NotificationSeverity::Info,
                            "/",
                            false,
                        );
                    }
                }
                BridgeEvent::SettingsRead(reading) => {
                    let got_usage = reading.usage.is_some();
                    self.state.apply_settings(reading);
                    if got_usage {
                        self.state.push_log("Configurações lidas da muse.ai.");
                    }
                }
                BridgeEvent::BridgeLog(line) => {
                    self.state.push_log(line);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            if i.modifiers.ctrl && i.key_pressed(Key::K) {
                self.palette_open = !self.palette_open;
                self.palette_query.clear();
                self.focus_palette = self.palette_open;
            }
            if i.modifiers.alt && i.key_pressed(Key::T) {
                self.active_tab = ActiveNavTab::NotificationsCenter;
            }
            if i.key_pressed(Key::Escape) && self.palette_open {
                self.palette_open = false;
            }
            if i.key_pressed(Key::F1) {
                self.active_tab = ActiveNavTab::CommandCenter;
            } else if i.key_pressed(Key::F2) {
                self.active_tab = ActiveNavTab::SentinelApprovals;
            } else if i.key_pressed(Key::F3) {
                self.active_tab = ActiveNavTab::CronsAndGoals;
            } else if i.key_pressed(Key::F4) {
                self.active_tab = ActiveNavTab::ConnectorsMatrix;
            } else if i.key_pressed(Key::F5) {
                self.active_tab = ActiveNavTab::IdentityAndVm;
            } else if i.key_pressed(Key::F6) {
                self.active_tab = ActiveNavTab::NotificationsCenter;
            }
        });
    }

    fn render_command_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let palette = self.theme.palette();
        let mut close_after = false;

        let mut show = true;
        egui::Window::new("Comandos rápidos").open(&mut show)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0))
            .fixed_size(egui::vec2(540.0, 340.0))
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(1.5_f32, palette.accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_query)
                        .hint_text("Buscar uma tela, ação ou tema")
                        .desired_width(ui.available_width()),
                );
                if std::mem::take(&mut self.focus_palette){edit.request_focus();}
                ui.add_space(8.0);

                let q = self.palette_query.trim().to_lowercase();
                let mut matches=0;
                egui::ScrollArea::vertical().max_height(266.0).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui, |ui| {
                    for (cmd,label) in addon::SKILLS{
                        let name=format!("{cmd}  {label}");
                        if !q.is_empty()&&name.to_lowercase().contains(&q){
                            matches+=1;
                            if ui.selectable_label(false,name).clicked(){self.command_center_ui.addon.invoke(cmd,"",&self.state,None);close_after=true;}
                        }
                    }
                    for tab in [ActiveNavTab::Home].into_iter().chain(ActiveNavTab::all()).chain([ActiveNavTab::About]) {
                        if !q.is_empty() && !tab.label().to_lowercase().contains(&q) {
                            continue;
                        }
                        matches+=1;
                        if ui
                            .selectable_label(false, format!("Ir para {}", tab.label()))
                            .clicked()
                        {
                            self.active_tab = tab;
                            close_after = true;
                        }
                    }

                    let actions = [
                        ("Abrir janela dedicada da muse.ai", "launch"),
                        ("Conectar à janela já aberta", "connect"),
                        ("Atualizar cota e configurações", "settings"),
                        ("Ativar máquina do agente", "wake"),
                        ("Abrir /feed na sessão web", "route:/feed"),
                        ("Abrir /ideas na sessão web", "route:/ideas"),
                        ("Abrir /goals na sessão web", "route:/goals"),
                        ("Abrir /library/artifacts na sessão web", "route:/library/artifacts"),
                        ("Testar notificação do sistema", "toast"),
                    ];

                    for (label, code) in actions {
                        if !q.is_empty() && !label.to_lowercase().contains(&q) {
                            continue;
                        }
                        matches+=1;
                        if ui.selectable_label(false, label).clicked() {
                            match code {
                                "launch" => {
                                    let _ = self.cmd_tx.send(
                                        BridgeCommand::LaunchDedicatedAppWindow {
                                            port: self.state.cdp_port,
                                        },
                                    );
                                }
                                "connect" => {
                                    let _ = self.cmd_tx.send(BridgeCommand::ConnectExistingCdp {
                                        port: self.state.cdp_port,
                                    });
                                }
                                "settings" => {
                                    let _ = self.cmd_tx.send(BridgeCommand::RefreshSettings);
                                }
                                "wake" => {
                                    let _ = self.cmd_tx.send(BridgeCommand::WakeCloudVm);
                                }
                                "toast" if self.demo.is_some()=>self.state.push_log("Demonstração local. Nenhuma notificação externa foi enviada."),
                                "toast" => {
                                    let _ = dispatch_windows_toast(
                                        welcome::NAME,
                                        "As notificações do aplicativo estão funcionando.",
                                        false,
                                    );
                                }
                                r if r.starts_with("route:") => {
                                    let route = r.trim_start_matches("route:").to_string();
                                    let _ = self
                                        .cmd_tx
                                        .send(BridgeCommand::NavigateMuseRoute { route });
                                }
                                _ => {}
                            }
                            close_after = true;
                        }
                    }

                    for t in SciFiTheme::all() {
                        let label = format!("Usar tema {}", t.name());
                        if !q.is_empty() && !label.to_lowercase().contains(&q) {
                            continue;
                        }
                        matches+=1;
                        if ui.selectable_label(false, label).clicked() {
                            self.theme = t;
                            close_after = true;
                        }
                    }
                    if matches==0{ui.label("Nenhum comando encontrado. Busque uma tela, ação ou tema.");}
                });
            });

        if close_after || !show {
            self.palette_open = false;
        }
    }
}

impl MuseNexusApp {
    fn render_ui(&mut self, ctx: &egui::Context) -> (egui::Rect, egui::Rect, egui::Rect) {
        self.drain_bridge_events();
        let ui = &mut self.command_center_ui;
        ui.addon.tick(&self.state, &mut ui.composer_text);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("nexo-reduce"), ui.addon.vault.prefs.reduce));
        self.handle_shortcuts(ctx);

        let palette = self.theme.palette();
        apply_egui_visuals(ctx, &palette);

        let mut action = None;
        let mut exit_demo = false;

        let mut theme_copy = self.theme;
        let mut active_tab_copy = self.active_tab;

        let top_rect = egui::TopBottomPanel::top("hud_top_panel")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                let hud_actions = render_hud_header(
                    ui,
                    &self.state,
                    &palette,
                    &mut theme_copy,
                    &mut active_tab_copy,
                    self.always_on_top,
                    &self.cmd_tx,
                    &self.logo,
                    self.demo.is_some(),
                );
                exit_demo = hud_actions.exit_demo;
                if hud_actions.command_palette_requested {
                    self.palette_open = !self.palette_open;
                    self.palette_query.clear();
                    self.focus_palette = self.palette_open;
                }
                if hud_actions.toggle_always_on_top {
                    self.always_on_top = !self.always_on_top;
                    let level = if self.always_on_top {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    };
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                }
            })
            .response
            .rect;

        self.theme = theme_copy;
        self.active_tab = active_tab_copy;

        let bottom_rect = egui::TopBottomPanel::bottom("hud_status_footer")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_panel)
                    .inner_margin(egui::Margin::symmetric(18, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("NEXO  /  BESTMIND").clicked() {
                        self.command_center_ui.addon.setup();
                    }
                    let state = &self.state;
                    let demo = self.demo.is_some();
                    let text = if demo {
                        "Dados fictícios".to_owned()
                    } else {
                        format!("CDP  {}", state.cdp_port)
                    };
                    ui.label(RichText::new(text).monospace().size(12.).color(if demo {
                        palette.warning
                    } else {
                        palette.accent
                    }));
                    ui.separator();
                    if let Some(tasks) = &state.scheduled_tasks {
                        ui.label(format!("{} tarefas", tasks.value.total));
                        ui.separator();
                    }
                    if let Some(n) = state.connected_connectors_count() {
                        ui.label(format!("{n} conectores ativos"));
                        ui.separator();
                    }
                    if let Some(u) = &state.usage {
                        if let Some(pct) = u.value.plan_pct {
                            ui.label(RichText::new(format!("Cota semanal  {pct:.0}%")).color(
                                if pct >= 80. {
                                    palette.warning
                                } else {
                                    palette.accent
                                },
                            ))
                            .on_hover_text(format!(
                                "Cota extra usada: {} · Leitura: {}",
                                u.value
                                    .bonus_pct
                                    .map_or("sem leitura".into(), |x| format!("{x:.0}%")),
                                u.read_at
                            ));
                        }
                    }
                    ui.add_space(5.);
                    let last = state
                        .bridge_logs
                        .last()
                        .map(String::as_str)
                        .unwrap_or("Pronto");
                    ui.add(
                        egui::Label::new(RichText::new(last).size(13.).color(palette.text_muted))
                            .truncate(),
                    )
                    .on_hover_text(last);
                });
            })
            .response
            .rect;
        let central_rect = egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg_deep)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| match self.active_tab {
                ActiveNavTab::Home | ActiveNavTab::About => {
                    action = welcome::welcome(
                        ui,
                        &palette,
                        &self.state,
                        self.active_tab == ActiveNavTab::About,
                        self.demo.is_some(),
                        &self.logo,
                    );
                }
                ActiveNavTab::CommandCenter => render_command_center(
                    ui,
                    &mut self.state,
                    &mut self.command_center_ui,
                    &palette,
                    &mut active_tab_copy,
                    &self.cmd_tx,
                ),
                ActiveNavTab::SentinelApprovals => {
                    render_sentinel_approvals(ui, &self.state, &palette, &self.cmd_tx);
                }
                ActiveNavTab::CronsAndGoals => render_crons_and_goals(
                    ui,
                    &mut self.state,
                    &mut self.crons_ui,
                    &palette,
                    &self.cmd_tx,
                ),
                ActiveNavTab::ConnectorsMatrix => render_connectors_matrix(
                    ui,
                    &self.state,
                    &mut self.connectors_ui,
                    &palette,
                    &self.cmd_tx,
                ),
                ActiveNavTab::IdentityAndVm => {
                    render_identity_and_vm(ctx, ui, &self.state, &palette, &self.cmd_tx);
                }
                ActiveNavTab::NotificationsCenter => render_notifications_center(
                    ui,
                    &mut self.state,
                    &mut self.notifications_ui,
                    &palette,
                    &self.cmd_tx,
                ),
            })
            .response
            .rect;

        self.active_tab = active_tab_copy;
        if exit_demo {
            self.leave_demo();
        }
        let port = self.state.cdp_port;
        match action {
            Some(Action::Demo) => self.enter_demo(ctx),
            Some(Action::Launch | Action::Connect) => {
                let cmd = if action == Some(Action::Launch) {
                    BridgeCommand::LaunchDedicatedAppWindow { port }
                } else {
                    BridgeCommand::ConnectExistingCdp { port }
                };
                if self.cmd_tx.send(cmd).is_ok() {
                    self.active_tab = ActiveNavTab::CommandCenter;
                } else {
                    self.state.bridge_state = domain::BridgeConnectionState::Error(
                        "A conexão está indisponível. Reinicie o aplicativo.".into(),
                    );
                }
            }
            Some(Action::Notes) => self.command_center_ui.addon.notes(),
            Some(Action::Pet) => self.command_center_ui.addon.pet_settings(),
            Some(Action::Resume) => self.active_tab = ActiveNavTab::CommandCenter,
            None => {}
        }
        self.render_command_palette(ctx);
        let ui = &mut self.command_center_ui;
        let a = &mut ui.addon;
        let prefs = &a.vault.prefs;
        match a
            .pet
            .show(ctx, palette, a.mood, !prefs.reduce, prefs.size, prefs.pin)
        {
            1 => self.active_tab = ActiveNavTab::CommandCenter,
            3 => a.setup(),
            4 => a.pet_settings(),
            _ => {}
        }
        let ready = self.state.bridge_state.is_live() && ui.pending.is_none();
        if let Some(content) = a.window(ctx, &palette, ready, &ui.composer_text) {
            if self
                .cmd_tx
                .send(BridgeCommand::SendChatMessage {
                    source: bridge::Source::Reviewed,
                    content,
                    route: Some(a.route().into()),
                })
                .is_ok()
            {
                ui.pending = Some(if a.from_draft() {
                    ui.composer_text.clone()
                } else {
                    String::new()
                });
            }
        }
        ctx.request_repaint_after(Duration::from_millis(180));
        (top_rect, bottom_rect, central_rect)
    }
}

impl eframe::App for MuseNexusApp {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let ui = &mut self.command_center_ui;
        ui.addon.remember(&ui.composer_text);
        let _ = ui.addon.vault.flush();
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Keep the design canvas usable on smaller windows and high-DPI displays.
        let size = ctx.screen_rect().size() * ctx.zoom_factor();
        let zoom = (size.x / 1020.).min(size.y / 680.).min(1.);
        if (ctx.zoom_factor() - zoom).abs() > 0.005 && zoom > 0. {
            ctx.set_zoom_factor(zoom);
        }
        if let Some(start) = &mut self.splash_start {
            let now = ctx.input(|i| i.time);
            if *start < 0. {
                *start = now;
            }
            let progress = ((now - *start) / 1.45) as f32;
            if progress < 1.
                && !ctx.input(|i| {
                    i.pointer.any_pressed()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
                })
            {
                welcome::splash(ctx, &self.theme.palette(), progress, !self.command_center_ui.addon.vault.prefs.reduce);
                ctx.request_repaint();
                return;
            }
            self.splash_start = None;
        }
        let _ = self.render_ui(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::BridgeConnectionState;

    #[test]
    fn all_views_fit_viewport_without_horizontal_or_vertical_overflow() {
        let mut violations = Vec::new();
        for viewport_size in [
            egui::vec2(1920., 1080.),
            egui::vec2(1366., 768.),
            egui::vec2(1420.0, 860.0),
            egui::vec2(1024.0, 680.0),
        ] {
            let ctx = egui::Context::default();
            let (cmd_tx, _cmd_rx) = mpsc::unbounded_channel();
            let (_evt_tx, evt_rx) = mpsc::unbounded_channel();
            let mut app = MuseNexusApp::new_with_channels(&ctx, cmd_tx, evt_rx);
            app.state.bridge_state = BridgeConnectionState::Error(
                "Conexão recusada: a porta CDP 9229 também expõe 7 site(s) fora da muse.ai (painel.example, blog.example, loja.example, contas.example, codigo.example, exemplo.test e mais 1). Qualquer programa no PC pode controlar essas abas por essa porta.".to_string(),
            );

            for mode in [
                ui::views::command_center::RightPanelMode::Atividade,
                ui::views::command_center::RightPanelMode::Aprovacoes,
                ui::views::command_center::RightPanelMode::Identidade,
            ] {
                app.active_tab = ActiveNavTab::CommandCenter;
                app.command_center_ui.right_panel_mode = mode;
                for _ in 0..2 {
                    let raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            viewport_size,
                        )),
                        ..Default::default()
                    };
                    let _ = ctx.run(raw, |ctx| {
                        let _ = app.render_ui(ctx);
                    });
                }
                let used = ctx.used_size();
                if used.x > viewport_size.x + 1.0 || used.y > viewport_size.y + 1.0 {
                    violations.push(format!(
                        "Overflow in CommandCenter({:?}) at {:?}: used={:?}",
                        mode, viewport_size, used
                    ));
                }
            }

            for tab in [ActiveNavTab::Home, ActiveNavTab::About]
                .into_iter()
                .chain(ActiveNavTab::all())
            {
                app.active_tab = tab;
                let mut rects = (
                    egui::Rect::NOTHING,
                    egui::Rect::NOTHING,
                    egui::Rect::NOTHING,
                );
                for _ in 0..2 {
                    let raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            viewport_size,
                        )),
                        ..Default::default()
                    };
                    let _ = ctx.run(raw, |ctx| {
                        rects = app.render_ui(ctx);
                    });
                }

                let used = ctx.used_size();
                if used.x > viewport_size.x + 1.0 {
                    violations.push(format!(
                        "Horizontal overflow in {:?} at {:?}: used_w={} > viewport_w={} | top={:?} bottom={:?} central={:?}",
                        tab, viewport_size, used.x, viewport_size.x, rects.0.size(), rects.1.size(), rects.2.size()
                    ));
                }
                if used.y > viewport_size.y + 1.0 {
                    violations.push(format!(
                        "Vertical overflow in {:?} at {:?}: used_h={} > viewport_h={} | top={:?} bottom={:?} central={:?}",
                        tab, viewport_size, used.y, viewport_size.y, rects.0.size(), rects.1.size(), rects.2.size()
                    ));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "Layout overflow detected:\n{}",
            violations.join("\n")
        );
    }
}
