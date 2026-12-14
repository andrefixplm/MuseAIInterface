use crate::bridge::BridgeCommand;
use crate::domain::{BridgeConnectionState, MuseWorkspaceState, NotificationSeverity};
use crate::system::dispatch_windows_toast;
use crate::ui::theme::{chamfered_card, title, wrapped_label, ThemePalette};
use egui::{RichText, Ui};

pub struct NotificationsUiState {
    pub severity_filter: Option<NotificationSeverity>,
    pub custom_cdp_port: String,
}

impl Default for NotificationsUiState {
    fn default() -> Self {
        Self {
            severity_filter: None,
            custom_cdp_port: "9229".to_string(),
        }
    }
}

pub fn render_notifications_center(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut NotificationsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    ui.label(title("Notificações", 25.0).color(palette.text_primary));
    ui.add_space(8.0);

    ui.columns(2, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("notifications_history")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                chamfered_card(ui, palette, "Histórico", None, |ui| {
                    render_history(ui, state, ui_state, palette);
                });
            });

        egui::ScrollArea::vertical()
            .id_salt("notifications_settings")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                chamfered_card(ui, palette, "Notificações do Windows", None, |ui| {
                    ui.checkbox(&mut state.windows_toast_enabled, "Exibir no Windows");
                    ui.add_enabled_ui(state.windows_toast_enabled, |ui| {
                        ui.checkbox(
                            &mut state.toast_only_critical,
                            "Somente pedidos de aprovação",
                        );
                    });
                    if ui.button("Enviar notificação de teste").clicked() {
                        send_test_notification(state);
                    }
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Conexão com a muse.ai", None, |ui| {
                    render_connection(ui, state, ui_state, palette, cmd_tx);
                });
            });
    });
}

fn severity_label(severity: NotificationSeverity) -> &'static str {
    severity.label()
}

fn render_history(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut NotificationsUiState,
    palette: &ThemePalette,
) {
    let unread = state.unread_notifications_count();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("{unread} não lidas"))
                .size(13.0)
                .color(palette.text_muted),
        );
        if ui
            .add_enabled(unread > 0, egui::Button::new("Marcar todas como lidas"))
            .clicked()
        {
            for notification in &mut state.notifications {
                notification.read = true;
            }
        }
    });
    egui::ComboBox::from_label("Tipo de notificação")
        .selected_text(ui_state.severity_filter.map_or("Todas", severity_label))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut ui_state.severity_filter, None, "Todas");
            for severity in [
                NotificationSeverity::SentinelAlert,
                NotificationSeverity::Activity,
                NotificationSeverity::CronCompleted,
                NotificationSeverity::Info,
            ] {
                ui.selectable_value(
                    &mut ui_state.severity_filter,
                    Some(severity),
                    severity_label(severity),
                );
            }
        });
    ui.add_space(6.0);

    let is_empty = state.notifications.is_empty();
    let mut filtered = state
        .notifications
        .iter_mut()
        .filter(|notification| {
            ui_state
                .severity_filter
                .is_none_or(|severity| notification.severity == severity)
        })
        .peekable();
    if filtered.peek().is_none() {
        let message = if is_empty {
            "As notificações recebidas aparecem aqui."
        } else {
            "Nenhuma notificação com esse filtro."
        };
        wrapped_label(ui, message, 13.0, palette.text_muted);
    }

    for notification in filtered {
        ui.separator();
        let color = match notification.severity {
            NotificationSeverity::SentinelAlert => palette.warning,
            NotificationSeverity::Activity => palette.accent,
            NotificationSeverity::CronCompleted => palette.success,
            NotificationSeverity::Info => palette.secondary,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(severity_label(notification.severity))
                    .size(13.0)
                    .strong()
                    .color(color),
            );
            ui.label(
                RichText::new(&notification.timestamp)
                    .size(13.0)
                    .color(palette.text_muted),
            );
        });
        ui.label(
            RichText::new(&notification.title)
                .size(15.0)
                .strong()
                .color(palette.text_primary),
        );
        wrapped_label(ui, &notification.body, 13.0, palette.text_muted);
        ui.horizontal_wrapped(|ui| {
            if notification.toasted_to_os {
                ui.label(
                    RichText::new("Enviada ao Windows")
                        .size(13.0)
                        .color(palette.text_muted),
                );
            }
            if !notification.read && ui.button("Marcar como lida").clicked() {
                notification.read = true;
            }
        });
        ui.add_space(5.0);
    }
}

fn send_test_notification(state: &mut MuseWorkspaceState) {
    let title = "Notificação de teste";
    let demo = crate::demo::is_demo(state);
    let message = if demo {
        "Teste simulado. A notificação aparece no histórico da demonstração."
    } else {
        "Esta é uma notificação de teste da muse.ai."
    };
    let sent = if demo {
        false
    } else {
        match dispatch_windows_toast(title, message, false) {
            Ok(()) => {
                state.push_log("Notificação de teste enviada ao Windows.");
                true
            }
            Err(error) => {
                state.push_log(error);
                false
            }
        }
    };
    state.push_notification(title, message, NotificationSeverity::Info, "/", sent);
    if demo {
        state.notifications[0].timestamp = crate::demo::DEMO_TIME.into();
    }
}

fn render_connection(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut NotificationsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    let (status, color) = match &state.bridge_state {
        BridgeConnectionState::StandbyTelemetry => ("Desconectado", palette.text_muted),
        BridgeConnectionState::LaunchingBrowser => ("Abrindo a janela", palette.accent),
        BridgeConnectionState::ConnectingCdp => ("Conectando", palette.accent),
        BridgeConnectionState::AuthenticatedLive { .. } if crate::demo::is_demo(state) => {
            ("Simulação local, sem conexão externa", palette.warning)
        }
        BridgeConnectionState::AuthenticatedLive { .. } => ("Conectado", palette.success),
        BridgeConnectionState::LoginRequired { .. } => {
            ("Login da Meta necessário", palette.warning)
        }
        BridgeConnectionState::Error(_) => ("Falha na conexão", palette.danger),
    };
    wrapped_label(ui, status, 14.0, color);

    let label = ui.label(RichText::new("Porta do navegador").size(13.0));
    let edit = ui
        .add(egui::TextEdit::singleline(&mut ui_state.custom_cdp_port).desired_width(96.0))
        .labelled_by(label.id);
    let port = ui_state
        .custom_cdp_port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0);
    if let Some(port) = port {
        if edit.changed() {
            state.cdp_port = port;
        }
    } else {
        wrapped_label(
            ui,
            "Informe uma porta entre 1 e 65.535.",
            13.0,
            palette.warning,
        );
    }
    ui.add_enabled_ui(port.is_some() && !crate::demo::is_demo(state), |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Abrir janela dedicada").clicked() {
                if let Some(port) = port {
                    state.cdp_port = port;
                    let _ = cmd_tx.send(BridgeCommand::LaunchDedicatedAppWindow { port });
                }
            }
            if ui.button("Conectar a uma janela").clicked() {
                if let Some(port) = port {
                    state.cdp_port = port;
                    let _ = cmd_tx.send(BridgeCommand::ConnectExistingCdp { port });
                }
            }
        });
    });

    ui.separator();
    ui.collapsing("Diagnóstico da conexão", |ui| {
        ui.collapsing("Seletores usados na muse.ai", |ui| {
            for selector in [
                "[data-message-item]",
                "[data-testid=\"hatch-status-panel-sliding-surface\"]",
                "[role=\"region\"][aria-label^=\"Notifications\"]",
            ] {
                wrapped_label(ui, selector, 13.0, palette.text_muted);
            }
        });
        if state.bridge_logs.is_empty() {
            wrapped_label(ui, "Nenhum evento registrado.", 13.0, palette.text_muted);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("connection_log")
                .max_height(160.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for log in &state.bridge_logs {
                        wrapped_label(ui, log, 13.0, palette.text_primary);
                    }
                });
        }
    });
}
