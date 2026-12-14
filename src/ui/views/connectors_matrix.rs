use crate::bridge::BridgeCommand;
use crate::domain::MuseWorkspaceState;
use crate::ui::theme::{chamfered_card, title, wrapped_label, ThemePalette};
use egui::{RichText, Ui};

#[derive(Default)]
pub struct ConnectorsUiState {
    pub search: String,
}

pub fn render_connectors_matrix(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    ui_state: &mut ConnectorsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    ui.label(title("Conectores", 25.0).color(palette.text_primary));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Atualizar configurações").clicked() {
            let _ = cmd_tx.send(BridgeCommand::RefreshSettings);
        }
        if ui.button("Gerenciar conectores na muse.ai").clicked() {
            let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                route: "settings:Conectores".to_string(),
            });
        }
    });
    ui.add_space(10.0);

    ui.columns(2, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("connectors_list")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                chamfered_card(ui, palette, "Integrações", None, |ui| {
                    let Some(reading) = &state.connectors else {
                        wrapped_label(
                            ui,
                            "Conecte a muse.ai ou atualize as configurações para consultar as integrações.",
                            13.0,
                            palette.text_muted,
                        );
                        return;
                    };

                    let search = ui.label(RichText::new("Buscar pelo nome").size(13.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.search)
                            .desired_width(ui.available_width()),
                    ).labelled_by(search.id);
                    let query = ui_state.search.trim().to_lowercase();
                    let filtered: Vec<_> = reading.value.iter()
                        .filter(|connector| connector.name.to_lowercase().contains(&query))
                        .collect();

                    let summary = format!(
                        "{} de {} exibidos · Leitura às {}",
                        filtered.len(), reading.value.len(), reading.read_at,
                    );
                    wrapped_label(ui, &summary, 13.0, palette.text_muted);
                    if reading.value.is_empty() {
                        wrapped_label(ui, "Nenhum conector na lista.", 13.0, palette.text_muted);
                    } else if filtered.is_empty() {
                        wrapped_label(ui, "Nenhum conector corresponde à busca.", 13.0, palette.text_muted);
                        if ui.button("Limpar busca").clicked() {
                            ui_state.search.clear();
                        }
                    }

                    for connector in filtered {
                        connection_row(ui, palette, &connector.name, connector.connected);
                    }
                });
            });

        egui::ScrollArea::vertical()
            .id_salt("connectors_details")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                chamfered_card(ui, palette, "Canais de mensagens", None, |ui| {
                    match &state.channels {
                        None => wrapped_label(ui, "Aguardando leitura das configurações.", 13.0, palette.text_muted),
                        Some(reading) if reading.value.is_empty() => {
                            wrapped_label(ui, "Nenhum canal na lista.", 13.0, palette.text_muted);
                        }
                        Some(reading) => {
                            wrapped_label(ui, &format!("Leitura às {}", reading.read_at), 13.0, palette.text_muted);
                            for channel in &reading.value {
                                connection_row(ui, palette, &channel.name, channel.connected);
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Dispositivos", None, |ui| {
                    match &state.devices {
                        None => wrapped_label(ui, "Aguardando leitura das configurações.", 13.0, palette.text_muted),
                        Some(reading) if reading.value.is_empty() => {
                            wrapped_label(ui, "Nenhum dispositivo na lista.", 13.0, palette.text_muted);
                        }
                        Some(reading) => {
                            wrapped_label(ui, &format!("{} dispositivos · Leitura às {}", reading.value.len(), reading.read_at), 13.0, palette.text_muted);
                            for device in &reading.value {
                                ui.separator();
                                ui.label(RichText::new(&device.name).size(14.0).strong().color(palette.text_primary));
                                wrapped_label(ui, &device.detail, 13.0, palette.text_muted);
                            }
                        }
                    }
                });
            });
    });
}

fn connection_row(ui: &mut Ui, palette: &ThemePalette, name: &str, connected: bool) {
    let (status, color) = if connected {
        ("Conectado", palette.success)
    } else {
        ("Disponível", palette.text_muted)
    };
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(name)
                .size(14.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.label(RichText::new(status).size(13.0).color(color));
    });
}
