use crate::bridge::BridgeCommand;
use crate::domain::{MuseWorkspaceState, TaskCadence};
use crate::ui::theme::{chamfered_card, title, wrapped_label, ThemePalette};
use egui::{RichText, Ui};

#[derive(Default)]
pub struct CronsGoalsUiState {
    pub new_title: String,
    pub pending: Option<(String, String)>,
    pub new_schedule: String,
    pub cadence_filter: Option<TaskCadence>,
}

pub fn render_crons_and_goals(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut CronsGoalsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(title("Tarefas e metas", 25.0).color(palette.text_primary));
        ui.add_space(8.);
        if ui.button("Abrir atividade na muse.ai").clicked() {
            let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                route: "panel:Atividade".to_string(),
            });
        }
    });
    ui.add_space(8.0);

    let wide = ui.available_width() >= 1180.;
    ui.columns(if wide { 3 } else { 2 }, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("scheduled_tasks")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                chamfered_card(ui, palette, "Tarefas programadas", None, |ui| {
                    render_tasks(ui, state, ui_state, palette, cmd_tx);
                });
            });

        egui::ScrollArea::vertical()
            .id_salt("tasks_goals_and_feed")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                chamfered_card(ui, palette, "Agendar nova tarefa", None, |ui| {
                    render_task_form(ui, ui_state, palette, cmd_tx, state.bridge_state.is_live());
                });
                ui.add_space(8.0);
                chamfered_card(ui, palette, "Metas", None, |ui| {
                    if ui.button("Abrir metas na muse.ai").clicked() {
                        let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                            route: "/goals".to_string(),
                        });
                    }
                    match &state.goals {
                        None => wrapped_label(
                            ui,
                            "Abra Metas na muse.ai para consultar a lista.",
                            13.0,
                            palette.text_muted,
                        ),
                        Some(reading) if reading.value.is_empty() => wrapped_label(
                            ui,
                            "Nenhuma meta em acompanhamento.",
                            13.0,
                            palette.text_muted,
                        ),
                        Some(reading) => {
                            wrapped_label(
                                ui,
                                &format!("Leitura às {}", reading.read_at),
                                13.0,
                                palette.text_muted,
                            );
                            for goal in &reading.value {
                                render_item(ui, palette, &goal.title, &goal.detail);
                            }
                        }
                    }
                });
                if !wide {
                    ui.add_space(8.);
                    render_feed(ui, state, palette, cmd_tx);
                }
            });
        if wide {
            egui::ScrollArea::vertical()
                .id_salt("feed")
                .auto_shrink([false, false])
                .show(&mut columns[2], |ui| {
                    render_feed(ui, state, palette, cmd_tx)
                });
        }
    });
}

fn render_feed(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    chamfered_card(ui, palette, "Publicações do feed", None, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, route) in [
                ("Abrir feed", "/feed"),
                ("Abrir ideias", "/ideas"),
                ("Abrir biblioteca", "/library/artifacts"),
            ] {
                if ui.button(label).clicked() {
                    let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
                        route: route.to_string(),
                    });
                }
            }
        });
        match &state.feed {
            None => wrapped_label(
                ui,
                "Abra o feed na muse.ai para consultar as publicações.",
                13.0,
                palette.text_muted,
            ),
            Some(reading) if reading.value.is_empty() => {
                wrapped_label(ui, "Nenhuma publicação no feed.", 13.0, palette.text_muted)
            }
            Some(reading) => {
                wrapped_label(
                    ui,
                    &format!("Leitura às {}", reading.read_at),
                    13.0,
                    palette.text_muted,
                );
                for item in &reading.value {
                    render_item(ui, palette, &item.title, &item.summary);
                }
            }
        }
    });
}

fn render_item(ui: &mut Ui, palette: &ThemePalette, name: &str, detail: &str) {
    ui.separator();
    ui.label(
        RichText::new(name)
            .size(14.0)
            .strong()
            .color(palette.text_primary),
    );
    if !detail.is_empty() {
        wrapped_label(ui, detail, 13.0, palette.text_muted);
    }
}

fn cadence_label(cadence: TaskCadence) -> &'static str {
    cadence.label()
}

fn render_tasks(
    ui: &mut Ui,
    state: &MuseWorkspaceState,
    ui_state: &mut CronsGoalsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    let Some(reading) = &state.scheduled_tasks else {
        wrapped_label(
            ui,
            "Abra o painel Atividade na muse.ai para consultar suas tarefas.",
            13.0,
            palette.text_muted,
        );
        return;
    };
    let tasks = &reading.value;
    wrapped_label(
        ui,
        &format!("{} tarefas · Leitura às {}", tasks.total, reading.read_at),
        13.0,
        palette.text_muted,
    );
    if tasks.visible.is_empty() {
        let message = if tasks.total == 0 {
            "Nenhuma tarefa programada."
        } else {
            "Nenhuma tarefa visível no painel Atividade."
        };
        wrapped_label(ui, message, 13.0, palette.text_muted);
        return;
    }
    if (tasks.visible.len() as u32) < tasks.total {
        wrapped_label(
            ui,
            &format!(
                "O painel mostra as próximas {} tarefas.",
                tasks.visible.len()
            ),
            13.0,
            palette.text_muted,
        );
    }
    egui::ComboBox::from_label("Frequência")
        .selected_text(ui_state.cadence_filter.map_or("Todas", cadence_label))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut ui_state.cadence_filter, None, "Todas");
            for cadence in [
                TaskCadence::Interval,
                TaskCadence::Daily,
                TaskCadence::Weekly,
                TaskCadence::Monthly,
                TaskCadence::Other,
            ] {
                ui.selectable_value(
                    &mut ui_state.cadence_filter,
                    Some(cadence),
                    cadence_label(cadence),
                );
            }
        });

    let mut filtered = tasks
        .visible
        .iter()
        .filter(|task| {
            ui_state
                .cadence_filter
                .is_none_or(|filter| task.cadence == filter)
        })
        .peekable();
    if filtered.peek().is_none() {
        wrapped_label(
            ui,
            "Nenhuma tarefa com essa frequência.",
            13.0,
            palette.text_muted,
        );
    }
    for task in filtered {
        render_item(ui, palette, &task.title, &task.schedule);
        if !task.next_run.is_empty() {
            wrapped_label(
                ui,
                &format!("Próxima execução · {}", task.next_run),
                13.0,
                palette.text_muted,
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    state.bridge_state.is_live(),
                    egui::Button::new("Solicitar execução agora"),
                )
                .on_hover_text("Envia um pedido à agente na conversa aberta.")
                .clicked()
            {
                let _ = cmd_tx.send(BridgeCommand::SendChatMessage {
                    route: None,
                    source: crate::bridge::Source::RunTask,
                    content: format!("Execute agora a tarefa programada: {}", task.title),
                });
            }
            if task.high_token_usage {
                ui.label(
                    RichText::new("Alto consumo de tokens")
                        .size(13.0)
                        .color(palette.warning),
                );
            }
        });
        ui.add_space(5.0);
    }
}

fn render_task_form(
    ui: &mut Ui,
    ui_state: &mut CronsGoalsUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
    connected: bool,
) {
    wrapped_label(
        ui,
        if connected {
            "O pedido será enviado na conversa aberta."
        } else {
            "Conecte a muse.ai para enviar o pedido."
        },
        13.0,
        palette.text_muted,
    );
    let name = ui.label(RichText::new("O que o agente deve fazer?").size(13.0));
    ui.add(egui::TextEdit::singleline(&mut ui_state.new_title).desired_width(ui.available_width()))
        .labelled_by(name.id);
    let schedule = ui.label(RichText::new("Quando? (opcional)").size(13.0));
    ui.add(
        egui::TextEdit::singleline(&mut ui_state.new_schedule)
            .hint_text("Ex.: todos os dias às 9h")
            .desired_width(ui.available_width()),
    )
    .labelled_by(schedule.id);

    let name = ui_state.new_title.trim();
    if ui
        .add_enabled(
            connected && ui_state.pending.is_none() && !name.is_empty(),
            egui::Button::new(if ui_state.pending.is_some() {
                "Enviando…"
            } else {
                "Enviar pedido"
            }),
        )
        .clicked()
    {
        let when = ui_state.new_schedule.trim();
        let content = if when.is_empty() {
            format!("Crie uma tarefa programada: {name}.")
        } else {
            format!("Crie uma tarefa programada: {name} ({when}).")
        };
        if cmd_tx
            .send(BridgeCommand::SendChatMessage {
                route: None,
                source: crate::bridge::Source::Schedule,
                content,
            })
            .is_ok()
        {
            ui_state.pending = Some((ui_state.new_title.clone(), ui_state.new_schedule.clone()));
        }
    }
}
