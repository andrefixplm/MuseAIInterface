use crate::bridge::BridgeCommand;
use crate::domain::{MuseWorkspaceState, NOT_READ};
use crate::ui::theme::{chamfered_card, draw_jane_neural_orb, title, wrapped_label, ThemePalette};
use egui::{Color32, RichText, Ui};

pub fn render_identity_and_vm(
    ctx: &egui::Context,
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    ui.label(title("Identidade e uso", 25.0).color(palette.text_primary));
    ui.add_space(8.0);

    ui.columns(2, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("identity_usage")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                chamfered_card(ui, palette, "Consumo do plano", None, |ui| {
                    render_usage(ui, state, palette, cmd_tx);
                });
            });
        egui::ScrollArea::vertical()
            .id_salt("identity_agent")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                let identity = &state.identity;
                chamfered_card(ui, palette, "Identidade da agente", None, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        draw_jane_neural_orb(ui, 48.0, identity.runtime_state, palette, if crate::demo::is_demo(state) {0.}else{ctx.input(|i| i.time)});
                        ui.vertical(|ui| {
                            ui.label(title(&identity.name, 20.0).color(palette.text_primary));
                            wrapped_label(ui, &identity.status_text, 13.0, palette.text_muted);
                        });
                    });
                    ui.add_space(6.0);
                    for (label, value) in [
                        ("Perfil (SOUL)", identity.soul_updated.as_deref()),
                        ("Memória", identity.memory_updated.as_deref()),
                    ] {
                        wrapped_label(
                            ui,
                            &format!("{} · {}", label, value.unwrap_or(NOT_READ)),
                            13.0,
                            palette.text_muted,
                        );
                    }
                    wrapped_label(ui, "As datas são consultadas quando Identidade está aberta na muse.ai.", 13.0, palette.text_muted);
                    if ui.button("Abrir identidade na muse.ai").clicked() {
                        let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                            route: "panel:Identidade".to_string(),
                        });
                    }
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Máquina virtual", None, |ui| {
                    let (status, color) = match identity.vm_awake {
                        Some(true) => ("Pedido de ativação aceito", palette.success),
                        Some(false) => ("Ativação não confirmada", palette.warning),
                        None => ("Aguardando confirmação", palette.text_muted),
                    };
                    wrapped_label(ui, status, 14.0, color);
                    wrapped_label(
                        ui,
                        "A muse.ai solicita a ativação ao abrir a página. Você também pode enviar um pedido manual, sujeito à aceitação do serviço.",
                        13.0,
                        palette.text_muted,
                    );
                    if let Some(last) = &identity.last_vm_wake {
                        wrapped_label(ui, &format!("Último pedido · {last}"), 13.0, palette.text_muted);
                    }
                    if ui.button("Solicitar ativação").clicked() {
                        let _ = cmd_tx.send(BridgeCommand::WakeCloudVm);
                    }
                });
            });
    });
}

fn render_usage(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    if ui.button("Atualizar dados de uso").clicked() {
        let _ = cmd_tx.send(BridgeCommand::RefreshSettings);
    }
    ui.add_space(6.0);
    if let Some(reading) = &state.usage {
        let usage = &reading.value;
        let plan_color = match usage.plan_pct {
            Some(percent) if percent >= 100.0 => palette.danger,
            Some(percent) if percent >= 80.0 => palette.warning,
            _ => palette.accent,
        };
        let plan_name = if usage.plan_label.is_empty() {
            "Cota semanal"
        } else {
            &usage.plan_label
        };
        usage_bar(ui, palette, plan_name, usage.plan_pct, plan_color);
        if !usage.plan_reset.is_empty() {
            wrapped_label(ui, &usage.plan_reset, 13.0, palette.text_muted);
        }
        if usage.plan_pct.is_some_and(|p| p >= 100.0) {
            wrapped_label(
                ui,
                "Cota semanal esgotada. O próximo uso consome tokens adicionais.",
                13.0,
                palette.danger,
            );
        }

        ui.add_space(10.0);
        usage_bar(
            ui,
            palette,
            "Tokens adicionais",
            usage.bonus_pct,
            palette.success,
        );
        for detail in [&usage.bonus_detail, &usage.bonus_expiry] {
            if !detail.is_empty() {
                wrapped_label(ui, detail, 13.0, palette.text_muted);
            }
        }
        ui.add_space(6.0);
        wrapped_label(
            ui,
            &format!("Leitura às {}", reading.read_at),
            13.0,
            palette.text_muted,
        );
    } else {
        wrapped_label(
            ui,
            "Atualize os dados para consultar a cota semanal e os tokens adicionais.",
            13.0,
            palette.text_muted,
        );
    }

    if let Some(tasks) = &state.scheduled_tasks {
        let mut heavy = tasks
            .value
            .visible
            .iter()
            .filter(|task| task.high_token_usage)
            .peekable();
        if heavy.peek().is_some() {
            ui.add_space(8.0);
            ui.separator();
            ui.label(title("Tarefas com alto consumo", 16.0).color(palette.text_primary));
            wrapped_label(
                ui,
                "Entre as tarefas exibidas no painel Atividade.",
                13.0,
                palette.text_muted,
            );
            for task in heavy {
                wrapped_label(
                    ui,
                    &format!("{} · {}", task.title, task.schedule),
                    13.0,
                    palette.text_primary,
                );
            }
        }
    }
}

fn usage_bar(
    ui: &mut Ui,
    palette: &ThemePalette,
    name: &str,
    percent: Option<f32>,
    color: Color32,
) {
    ui.label(
        RichText::new(name)
            .size(15.0)
            .strong()
            .color(palette.text_primary),
    );
    if let Some(percent) = percent.filter(|p| p.is_finite()) {
        let label = format!("{percent:.0}% usado");
        ui.label(RichText::new(&label).size(13.0).color(palette.text_primary));
        ui.add(
            egui::ProgressBar::new((percent / 100.0).clamp(0.0, 1.0))
                .desired_width(ui.available_width())
                .desired_height(12.0)
                .fill(color),
        )
        .on_hover_text(label);
    } else {
        wrapped_label(ui, "Percentual indisponível.", 13.0, palette.text_muted);
    }
}
