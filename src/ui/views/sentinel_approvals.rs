use crate::bridge::BridgeCommand;
use crate::domain::MuseWorkspaceState;
use crate::ui::theme::{chamfered_card, title, wrapped_label, ThemePalette};
use egui::{RichText, Ui};

pub fn render_sentinel_approvals(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    ui.label(title("Aprovações e permissões", 25.0).color(palette.text_primary));
    ui.add_space(8.0);

    ui.columns(2, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("security_permissions")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                chamfered_card(ui, palette, "Pedidos de aprovação", Some(palette.warning), |ui| {
                    wrapped_label(ui, "Revise e responda aos pedidos do agente na muse.ai.", 13.0, palette.text_muted);
                    if ui.button("Abrir aprovações na muse.ai").clicked() {
                        let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                            route: "panel:Aprovações".to_string(),
                        });
                    }
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Permissões", None, |ui| {
                    match &state.permissions {
                        None => wrapped_label(
                            ui, "Atualize as configurações para consultar as permissões.", 13.0, palette.text_muted,
                        ),
                        Some(reading) => {
                            wrapped_label(ui, &format!("Leitura às {}", reading.read_at), 13.0, palette.text_muted);
                            let p = &reading.value;
                            egui::Grid::new("permission_counts")
                                .striped(true)
                                .spacing([18.0, 6.0])
                                .show(ui, |ui| {
                                    for (name, count) in [
                                        ("Conectores", p.connectors),
                                        ("Sites", p.sites),
                                        ("Espaços", p.spaces),
                                        ("Tarefas programadas", p.scheduled_tasks),
                                        ("Acesso direto à rede", p.direct_network_protocols),
                                    ] {
                                        ui.label(RichText::new(name).size(13.0));
                                        let value = count.map_or_else(|| "Sem leitura".to_string(), |n| n.to_string());
                                        ui.label(RichText::new(value).size(13.0).strong().color(if count.is_some() {
                                            palette.text_primary
                                        } else {
                                            palette.text_muted
                                        }));
                                        ui.end_row();
                                    }
                                });
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Atualizar configurações").clicked() {
                            let _ = cmd_tx.send(BridgeCommand::RefreshSettings);
                        }
                        if ui.button("Gerenciar permissões").clicked() {
                            let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                                route: "settings:Permissões".to_string(),
                            });
                        }
                    });
                });
            });

        egui::ScrollArea::vertical()
            .id_salt("security_storage")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                chamfered_card(ui, palette, "Armazenamento seguro", None, |ui| {
                    wrapped_label(ui, "A lista mostra os sites e as contas mascaradas.", 13.0, palette.text_muted);
                    match &state.credentials {
                        None => wrapped_label(ui, "Aguardando leitura das configurações.", 13.0, palette.text_muted),
                        Some(reading) if reading.value.is_empty() => {
                            wrapped_label(ui, "Nenhuma senha salva.", 13.0, palette.text_muted);
                        }
                        Some(reading) => {
                            wrapped_label(ui, &format!("{} contas · Leitura às {}", reading.value.len(), reading.read_at), 13.0, palette.text_muted);
                            for credential in &reading.value {
                                ui.separator();
                                ui.label(RichText::new(&credential.domain).size(14.0).strong().color(palette.text_primary));
                                wrapped_label(ui, &credential.account_mask, 13.0, palette.text_muted);
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Conexão com o navegador", None, |ui| {
                    wrapped_label(
                        ui,
                        &format!(
                            "A conexão pela porta {} aceita apenas abas da muse.ai ou do login da Meta. A porta permite que programas neste computador controlem as abas da janela.",
                            state.cdp_port
                        ),
                        13.0,
                        palette.text_muted,
                    );
                });
            });
    });
}
