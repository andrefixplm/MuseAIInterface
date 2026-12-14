use crate::bridge::BridgeCommand;
use crate::domain::{ChatMessage, MessageRole, MuseWorkspaceState, NOT_READ};
use crate::ui::theme::{title, wrapped_label, ThemePalette};
use crate::ui::ActiveNavTab;
use egui::{
    Align, Button, CornerRadius, Frame, Key, Layout, Margin, Modifiers, RichText, ScrollArea,
    Stroke, TextEdit, Ui,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelMode {
    Atividade,
    Aprovacoes,
    Identidade,
}

pub struct CommandCenterUiState {
    pub addon: crate::addon::Addon,
    pub composer_text: String,
    pub pending: Option<String>,
    pub right_panel_mode: RightPanelMode,
    pub thread_filter: String,
}

impl Default for CommandCenterUiState {
    fn default() -> Self {
        Self {
            addon: Default::default(),
            composer_text: String::new(),
            pending: None,
            right_panel_mode: RightPanelMode::Atividade,
            thread_filter: String::new(),
        }
    }
}

const COLUMN_GAP: f32 = 12.0;

pub fn render_command_center(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut CommandCenterUiState,
    palette: &ThemePalette,
    active_tab: &mut ActiveNavTab,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    let width = (ui.available_width() - COLUMN_GAP * 2.0).max(0.0);
    let height = ui.available_height();
    let left = (width * 0.20).min(290.0).floor();
    let right = (width * 0.25).min(360.0).floor();
    let center = width - left - right;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = COLUMN_GAP;
        column(ui, left, height, |ui| {
            render_left_column(ui, state, ui_state, palette, active_tab, cmd_tx);
        });
        column(ui, center, height, |ui| {
            render_center_column(ui, state, ui_state, palette, cmd_tx);
        });
        column(ui, right, height, |ui| {
            render_right_column(ui, state, ui_state, palette, active_tab, cmd_tx);
        });
    });
}

fn column(ui: &mut Ui, width: f32, height: f32, render: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_width(width);
            ui.set_height(height);
            render(ui);
        },
    );
}

fn surface(ui: &mut Ui, palette: &ThemePalette, render: impl FnOnce(&mut Ui)) {
    let frame = Frame::NONE
        .fill(palette.bg_panel)
        .stroke(Stroke::new(
            1.0_f32,
            palette.text_muted.gamma_multiply(0.26),
        ))
        .inner_margin(Margin::same(12))
        .corner_radius(CornerRadius::same(8));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width().max(0.0));
        ui.set_height(ui.available_height().max(0.0));
        ui.spacing_mut().item_spacing.y = 6.0;
        render(ui);
    });
}

fn heading(ui: &mut Ui, text: &str, palette: &ThemePalette) {
    ui.label(title(text, 17.0).color(palette.text_primary));
}

fn guidance(ui: &mut Ui, heading_text: &str, detail: &str, palette: &ThemePalette) {
    ui.label(
        RichText::new(heading_text)
            .strong()
            .color(palette.text_primary),
    );
    wrapped_label(ui, detail, 12.0, palette.text_muted);
}

fn render_left_column(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut CommandCenterUiState,
    palette: &ThemePalette,
    active_tab: &mut ActiveNavTab,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    surface(ui, palette, |ui| {
        heading(ui, "Na muse.ai", palette);
        for (label, route, target_tab) in [
            ("Conversa", "/", None),
            (
                "Feed de atividade",
                "/feed",
                Some(ActiveNavTab::CronsAndGoals),
            ),
            (
                "Ideias e fluxos",
                "/ideas",
                Some(ActiveNavTab::CronsAndGoals),
            ),
            ("Metas", "/goals", Some(ActiveNavTab::CronsAndGoals)),
            ("Biblioteca", "/library/artifacts", None),
        ] {
            if ui
                .add(Button::new(label).frame(false))
                .on_hover_text(format!("Abrir {label} na muse.ai"))
                .clicked()
            {
                if let Some(tab) = target_tab {
                    *active_tab = tab;
                }
                navigate(cmd_tx, route);
            }
        }

        ui.add_space(4.0);
        ui.separator();
        ui_state.addon.toolbar(ui, state);
        ui.separator();
        heading(ui, "Conversas", palette);
        ui.add(
            TextEdit::singleline(&mut ui_state.thread_filter)
                .hint_text("Buscar conversa")
                .desired_width(ui.available_width()),
        );

        let filter = ui_state.thread_filter.trim().to_lowercase();
        let mut clicked_idx = None;
        ScrollArea::vertical()
            .id_salt("conversation-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if state.threads.is_empty() {
                    guidance(
                        ui,
                        "Nenhuma conversa",
                        "Abra uma conversa na muse.ai para vê-la aqui.",
                        palette,
                    );
                    return;
                }

                let mut has_match = false;
                for (idx, thread) in state.threads.iter().enumerate() {
                    if !thread.title.to_lowercase().contains(&filter) {
                        continue;
                    }
                    has_match = true;
                    let selected = state.active_thread_idx == idx;
                    let mut label = RichText::new(&thread.title).size(13.0);
                    if selected || thread.unread {
                        label = label.strong();
                    }
                    let row = Button::new(label)
                        .selected(selected)
                        .truncate()
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    let hover = if thread.unread {
                        format!("{} · Não lida", thread.title)
                    } else {
                        thread.title.clone()
                    };
                    if ui.add(row).on_hover_text(hover).clicked() {
                        clicked_idx = Some(idx);
                    }
                }
                if !has_match {
                    guidance(ui, "Nenhum resultado", "Tente outro termo.", palette);
                }
            });

        if let Some(idx) = clicked_idx {
            state.active_thread_idx = idx;
            state.threads[idx].unread = false;
        }
    });
}

fn render_center_column(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut CommandCenterUiState,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    let thread = state.threads.get(state.active_thread_idx);
    let agent_name = state.identity.name.trim();
    let agent_name = if agent_name.is_empty() {
        "Assistente"
    } else {
        agent_name
    };
    let fallback_title = format!("Conversa com {agent_name}");
    let conversation = thread
        .map(|thread| thread.title.trim())
        .filter(|title| !title.is_empty())
        .unwrap_or(&fallback_title);
    let is_live = state.bridge_state.is_live();
    let mut should_send = false;

    surface(ui, palette, |ui| {
        ui.add(egui::Label::new(title(conversation, 24.0).color(palette.text_primary)).truncate())
            .on_hover_text(conversation);
        ui.separator();

        // Reserve espaço para a escrita antes de dimensionar o histórico.
        should_send = egui::TopBottomPanel::bottom("conversation-composer")
            .frame(Frame::NONE)
            .exact_height(154.0)
            .show_separator_line(false)
            .show_inside(ui, |ui| {
                ui.separator();
                render_composer(ui, ui_state, is_live, palette)
            })
            .inner;

        ScrollArea::vertical()
            .id_salt(("conversation-history", thread.map(|thread| &thread.id)))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if let Some(thread) = thread.filter(|thread| !thread.messages.is_empty()) {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    for msg in &thread.messages {
                        render_chat_message(ui, msg, agent_name, palette, cmd_tx);
                        if msg.role==MessageRole::Assistant&&!crate::demo::is_demo(state){
                            ui.push_id(&msg.id,|ui|{ui.horizontal_wrapped(|ui|{
                                for (label,cmd) in [("Conferir","/conferir"),("Memorizar","/memorizar"),("Registrar decisão","/decisao")]{
                                    if ui.small_button(label).clicked(){ui_state.addon.invoke(cmd,&msg.content,state,None);}
                                }
                            });});
                        }
                    }
                } else {
                    ui.add_space(12.0);
                    if is_live {
                        guidance(
                            ui,
                            "Comece uma conversa",
                            "Escreva uma mensagem ou escolha um dos atalhos abaixo.",
                            palette,
                        );
                    } else {
                        guidance(
                            ui,
                            "Conecte a sessão da muse.ai",
                            "Clique em Abrir muse.ai no topo. Entre na sua conta para ver a conversa aberta aqui.",
                            palette,
                        );
                    }
                }
            });
    });

    if should_send
        && !ui_state.addon.intercept(&ui_state.composer_text, state)
        && dispatch_user_message(state, ui_state.composer_text.trim(), cmd_tx)
    {
        ui_state.pending = Some(ui_state.composer_text.clone());
    }
}

fn render_composer(
    ui: &mut Ui,
    ui_state: &mut CommandCenterUiState,
    is_live: bool,
    palette: &ThemePalette,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(title("Sua mensagem", 15.).color(palette.text_primary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(if is_live {
                    "Enter envia · Shift + Enter quebra a linha"
                } else {
                    "Conecte a muse.ai para enviar"
                })
                .size(12.)
                .color(palette.text_muted),
            );
        });
    });
    ui.horizontal_wrapped(|ui| {
        for (label, preset) in [
            (
                "Resumo do dia",
                "Me dá um resumo do que você fez hoje e do que está pendente.",
            ),
            ("Aprovações", "Tem alguma aprovação esperando por mim?"),
            (
                "Consumo das tarefas",
                "Quais tarefas programadas gastam mais tokens? Dá para reduzir a frequência delas?",
            ),
        ] {
            if ui.button(label).clicked() {
                ui_state.composer_text = preset.to_owned();
            }
        }
    });

    let mut submit_key = false;
    let mut submit_button = false;
    ui.horizontal_top(|ui| {
        let button_width = 99.0;
        let edit_width =
            (ui.available_width() - button_width - ui.spacing().item_spacing.x).max(1.0);
        ui.allocate_ui_with_layout(
            egui::vec2(edit_width, 52.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(edit_width);
                ScrollArea::vertical()
                    .id_salt("composer-scroll")
                    .max_height(52.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let editor_id = egui::Id::new("muse-composer");
                        if ui.memory(|memory| memory.has_focus(editor_id)) {
                            submit_key = ui.input_mut(|input| {
                                input.modifiers.matches_exact(Modifiers::NONE)
                                    && input.consume_key(Modifiers::NONE, Key::Enter)
                            });
                        }
                        ui.add(
                            TextEdit::multiline(&mut ui_state.composer_text)
                                .id(editor_id)
                                .hint_text("Escreva sua mensagem")
                                .desired_rows(2)
                                .desired_width(ui.available_width())
                                .margin(Margin::symmetric(8, 6)),
                        );
                    });
            },
        );

        let button = Button::new(
            RichText::new(if ui_state.pending.is_some() {
                "Enviando…"
            } else {
                "Enviar"
            })
            .strong()
            .color(palette.bg_deep),
        )
        .min_size(egui::vec2(button_width, 40.0))
        .fill(palette.accent);
        submit_button = ui
            .add_enabled(
                is_live && ui_state.pending.is_none() && !ui_state.composer_text.trim().is_empty(),
                button,
            )
            .clicked();
    });

    is_live
        && ui_state.pending.is_none()
        && !ui_state.composer_text.trim().is_empty()
        && (submit_key || submit_button)
}

fn render_chat_message(
    ui: &mut Ui,
    msg: &ChatMessage,
    agent_name: &str,
    palette: &ThemePalette,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    let (fill, author_color, fallback, alignment) = match msg.role {
        MessageRole::User => (palette.bg_card_elevated, palette.accent, "Você", Align::Max),
        MessageRole::Assistant => (
            palette.bg_card,
            palette.text_primary,
            agent_name,
            Align::Min,
        ),
        MessageRole::System => (palette.bg_panel, palette.text_muted, "Sistema", Align::Min),
    };
    let author = if msg.author.trim().is_empty() {
        fallback
    } else {
        &msg.author
    };
    let width = (ui.available_width() * 0.89).min(720.0);
    ui.with_layout(Layout::top_down(alignment), |ui| {
        let card = Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, author_color.gamma_multiply(0.22)))
            .inner_margin(Margin::symmetric(12, 10))
            .corner_radius(CornerRadius::same(8));
        card.show(ui, |ui| {
            ui.set_width((width - card.total_margin().sum().x).max(1.0));
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.spacing_mut().interact_size.y = 18.;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(author)
                        .size(12.0)
                        .strong()
                        .color(author_color),
                );
                if !msg.timestamp.trim().is_empty() {
                    ui.label(
                        RichText::new(&msg.timestamp)
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                }
            });
            wrapped_label(ui, &msg.content, 15.0, palette.text_primary);
            if let Some(card) = &msg.tool_card {
                ui.add_space(4.0);
                Frame::NONE
                    .fill(palette.bg_panel)
                    .stroke(Stroke::new(
                        1.0_f32,
                        palette.text_muted.gamma_multiply(0.24),
                    ))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(9))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&card.title)
                                .strong()
                                .color(palette.text_primary),
                        );
                        wrapped_label(ui, &card.tool_name, 12.5, palette.text_muted);
                        wrapped_label(ui, &card.detail, 12.0, palette.text_primary);
                        if ui.button(&card.action_label).clicked() {
                            navigate(cmd_tx, "/");
                        }
                    });
            }
        });
    });
}

fn dispatch_user_message(
    state: &mut MuseWorkspaceState,
    content: &str,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) -> bool {
    // O histórico espelha a conversa na muse.ai e recebe a mensagem na próxima leitura.
    let sent = cmd_tx.send(BridgeCommand::SendChatMessage {
        source: crate::bridge::Source::Composer,
        route: None,
        content: content.to_string(),
    });
    if sent.is_err() {
        state.push_log("Não foi possível enviar a mensagem. Verifique a conexão.");
    }
    sent.is_ok()
}

fn navigate(cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>, route: &str) {
    let _ = cmd_tx.send(BridgeCommand::NavigateMuseRoute {
        route: route.to_owned(),
    });
}

fn render_right_column(
    ui: &mut Ui,
    state: &mut MuseWorkspaceState,
    ui_state: &mut CommandCenterUiState,
    palette: &ThemePalette,
    active_tab: &mut ActiveNavTab,
    cmd_tx: &tokio::sync::mpsc::UnboundedSender<BridgeCommand>,
) {
    surface(ui, palette, |ui| {
        ui_state.addon.panel(ui, palette);
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (RightPanelMode::Atividade, "Atividade"),
                (RightPanelMode::Aprovacoes, "Aprovações"),
                (RightPanelMode::Identidade, "Identidade"),
            ] {
                let selected = ui_state.right_panel_mode == mode;
                if ui.add(Button::new(label).selected(selected)).clicked() {
                    ui_state.right_panel_mode = mode;
                }
            }
        });
        ui.separator();

        ScrollArea::vertical()
            .id_salt(("jane-context", ui_state.right_panel_mode as u8))
            .auto_shrink([false, false])
            .show(ui, |ui| match ui_state.right_panel_mode {
                RightPanelMode::Atividade => {
                    if let Some(pct) = state
                        .usage
                        .as_ref()
                        .and_then(|u| u.value.plan_pct)
                        .filter(|p| p.is_finite())
                    {
                        let color = if pct >= 80. {
                            palette.warning
                        } else {
                            palette.accent
                        };
                        ui.horizontal(|ui| {
                            ui.label(title(format!("{pct:.0}%"), 24.).color(color));
                            ui.label("da cota semanal");
                        });
                        ui.add(
                            egui::ProgressBar::new((pct / 100.).clamp(0., 1.))
                                .desired_width(ui.available_width())
                                .desired_height(7.)
                                .fill(color),
                        );
                        ui.add_space(7.);
                    }
                    if let Some(tasks) = &state.scheduled_tasks {
                        let count = match tasks.value.total {
                            0 => "Nenhuma tarefa programada".to_owned(),
                            1 => "1 tarefa programada".to_owned(),
                            total => format!("{total} tarefas programadas"),
                        };
                        ui.label(RichText::new(count).strong().color(palette.text_primary));
                        wrapped_label(
                            ui,
                            &format!("Leitura às {}", tasks.read_at),
                            12.5,
                            palette.text_muted,
                        );
                        if ui.button("Ver tarefas e metas").clicked() {
                            *active_tab = ActiveNavTab::CronsAndGoals;
                        }
                        for task in &tasks.value.visible {
                            Frame::NONE
                                .fill(palette.bg_card)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    wrapped_label(ui, &task.title, 13.0, palette.text_primary);
                                    wrapped_label(
                                        ui,
                                        &format!("{} · {}", task.next_run, task.schedule),
                                        12.5,
                                        palette.text_muted,
                                    );
                                    if task.high_token_usage {
                                        wrapped_label(
                                            ui,
                                            "Alto consumo de tokens",
                                            12.5,
                                            palette.warning,
                                        );
                                    }
                                });
                        }
                    } else {
                        guidance(
                            ui,
                            "Tarefas programadas",
                            "Abra Atividade na muse.ai para consultar as tarefas.",
                            palette,
                        );
                    }
                    if state.unread_activity {
                        ui.label(RichText::new("Nova atividade na muse.ai").color(palette.warning));
                    }
                    if ui.button("Abrir Atividade na muse.ai").clicked() {
                        navigate(cmd_tx, "panel:Atividade");
                    }
                }
                RightPanelMode::Aprovacoes => {
                    guidance(
                        ui,
                        "Revisar aprovações",
                        "Abra Aprovações na muse.ai para aceitar ou recusar uma solicitação.",
                        palette,
                    );
                    if ui.button("Abrir Aprovações na muse.ai").clicked() {
                        navigate(cmd_tx, "panel:Aprovações");
                    }
                    if ui.button("Permissões e cofre").clicked() {
                        *active_tab = ActiveNavTab::SentinelApprovals;
                    }
                }
                RightPanelMode::Identidade => {
                    let usage = state.usage.as_ref().map(|usage| &usage.value);
                    for (label, value) in [
                        ("Cota semanal", usage.and_then(|usage| usage.plan_pct)),
                        ("Tokens adicionais", usage.and_then(|usage| usage.bonus_pct)),
                    ] {
                        let value =
                            value.map_or_else(|| NOT_READ.to_owned(), |pct| format!("{pct:.0}%"));
                        wrapped_label(
                            ui,
                            &format!("{label} · {value}"),
                            12.0,
                            palette.text_primary,
                        );
                    }
                    ui.add_space(4.0);
                    for (label, value) in [
                        ("Perfil atualizado", &state.identity.soul_updated),
                        ("Memória atualizada", &state.identity.memory_updated),
                    ] {
                        let value = value.as_deref().unwrap_or(NOT_READ);
                        wrapped_label(ui, &format!("{label} · {value}"), 12.5, palette.text_muted);
                    }
                    if ui.button("Utilização e identidade").clicked() {
                        *active_tab = ActiveNavTab::IdentityAndVm;
                    }
                    if ui.button("Abrir Identidade na muse.ai").clicked() {
                        navigate(cmd_tx, "panel:Identidade");
                    }
                }
            });
    });
}
