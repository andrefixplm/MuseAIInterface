use super::{theme::*, ActiveNavTab};
use crate::{
    bridge::BridgeCommand,
    domain::{BridgeConnectionState as Connection, MuseWorkspaceState},
};
use egui::{vec2, Align, Button, Layout, RichText, Stroke, Ui};
use tokio::sync::mpsc::UnboundedSender;
pub const COFFEE: &str = "https://www.buymeacoffee.com/andrefixplm";
pub const CHANNEL: &str = "https://www.youtube.com/@INOVEWARE";

#[derive(Default)]
pub struct HudActions {
    pub command_palette_requested: bool,
    pub toggle_always_on_top: bool,
    pub exit_demo: bool,
}

pub fn support(ui: &mut Ui, p: &ThemePalette) {
    let response = ui.add(
        Button::new(title("Buy Me a Coffee", 15.).color(INK))
            .fill(p.warning)
            .min_size(vec2(151., 34.)),
    );
    if response.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(COFFEE));
    }
    response.on_hover_text("Apoie o desenvolvimento do aplicativo");
}

fn nav(ui: &mut Ui, tab: ActiveNavTab, active: &mut ActiveNavTab, label: String, p: &ThemePalette) {
    let selected = *active == tab;
    let response = ui.add(
        Button::new(RichText::new(label).size(14.).color(if selected {
            p.accent
        } else {
            p.text_primary
        }))
        .frame(false)
        .min_size(vec2(0., 32.)),
    );
    if response.clicked() {
        *active = tab;
    }
    if selected || response.hovered() || response.has_focus() {
        let r = response.rect;
        ui.painter().line_segment(
            [r.left_bottom(), r.right_bottom()],
            Stroke::new(if selected { 2.5 } else { 1_f32 }, p.accent),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_hud_header(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    p: &ThemePalette,
    current_theme: &mut SciFiTheme,
    active: &mut ActiveNavTab,
    always_on_top: bool,
    tx: &UnboundedSender<BridgeCommand>,
    logo: &egui::TextureHandle,
    demo: bool,
) -> HudActions {
    let mut actions = HudActions::default();
    let compact = ui.available_width() < 1190.;
    let live = state.bridge_state.is_live();
    let busy = matches!(
        state.bridge_state,
        Connection::LaunchingBrowser | Connection::ConnectingCdp
    );
    ui.horizontal(|ui| {
        ui.set_height(42.);
        if ui
            .add(
                egui::Image::new((logo.id(), vec2(40., 40.)))
                    .corner_radius(6)
                    .sense(egui::Sense::click()),
            )
            .on_hover_text("Voltar ao início")
            .clicked()
        {
            *active = ActiveNavTab::Home;
        }
        ui.label(title("MUSE AI Interface", if compact { 18. } else { 21. }));
        if !compact {
            ui.label(RichText::new("by Andreunix").size(13.).color(p.text_muted));
        }
        ui.add_space(6.);
        let color = match state.bridge_state {
            Connection::AuthenticatedLive { .. } if !demo => p.success,
            Connection::Error(_) => p.danger,
            Connection::StandbyTelemetry => p.text_muted,
            _ => p.warning,
        };
        if busy {
            ui.spinner();
        }
        draw_tactical_badge(
            ui,
            if demo {
                "Demonstração"
            } else {
                state.bridge_state.badge_text()
            },
            color,
            p,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            support(ui, p);
            ui.add_space(4.);
            if ui.button("Comandos  Ctrl+K").clicked() {
                actions.command_palette_requested = true;
            }
            if ui
                .selectable_label(
                    always_on_top,
                    if always_on_top { "Desafixar" } else { "Fixar" },
                )
                .on_hover_text("Manter a janela em primeiro plano")
                .clicked()
            {
                actions.toggle_always_on_top = true;
            }
            egui::ComboBox::from_id_salt("theme")
                .width(106.)
                .selected_text(current_theme.name())
                .show_ui(ui, |ui| {
                    for theme in SciFiTheme::all() {
                        ui.selectable_value(current_theme, theme, theme.name());
                    }
                })
                .response
                .on_hover_text("Tema de cores");
        });
    });
    ui.add_space(2.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = if compact { 11. } else { 23. };
        if compact {
            ui.spacing_mut().button_padding.x = 6.;
        }
        for tab in [ActiveNavTab::Home]
            .into_iter()
            .chain(ActiveNavTab::all())
            .chain([ActiveNavTab::About])
        {
            let mut text = tab.label().to_owned();
            let unread = state.unread_notifications_count();
            if tab == ActiveNavTab::NotificationsCenter && unread > 0 {
                text.push_str(&format!(" ({unread})"));
            }
            nav(ui, tab, active, text, p);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let port = state.cdp_port;
            let send = |cmd| {
                let _ = tx.send(cmd);
            };
            if demo {
                if ui.button("Sair da demonstração").clicked() {
                    actions.exit_demo = true;
                }
            } else if live {
                if ui.button("Desconectar").clicked() {
                    send(BridgeCommand::Disconnect);
                }
                if ui
                    .button("Ler cota")
                    .on_hover_text("Atualizar cota, permissões e conectores pela janela da muse.ai")
                    .clicked()
                {
                    send(BridgeCommand::RefreshSettings);
                }
                if ui.button("Sincronizar").clicked() {
                    send(BridgeCommand::SyncNow);
                }
            } else if *active != ActiveNavTab::Home {
                if ui
                    .add_enabled(
                        !busy,
                        Button::new(title("Abrir muse.ai", 14.).color(INK)).fill(BLUE),
                    )
                    .on_hover_text("Abrir uma janela dedicada e conectar")
                    .clicked()
                {
                    send(BridgeCommand::LaunchDedicatedAppWindow { port });
                }
                if ui
                    .add_enabled(!busy, Button::new("Conectar"))
                    .on_hover_text(format!("Usar a janela dedicada já aberta na porta {port}"))
                    .clicked()
                {
                    send(BridgeCommand::ConnectExistingCdp { port });
                }
            }
        });
    });
    if let Connection::Error(msg) = &state.bridge_state {
        ui.horizontal(|ui| {
            ui.colored_label(p.danger, "Falha ao conectar");
            ui.add(egui::Label::new(RichText::new(msg).color(p.text_primary)).truncate())
                .on_hover_text(msg);
        });
    }
    actions
}
