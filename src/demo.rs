//! Workspace determinístico para explorar a interface sem conectar a serviços.
use crate::bridge::BridgeCommand;
use crate::domain::*;

const DEMO_MARKER: &str = "MUSE_DEMO_LOCAL_ONLY_1214";
pub const DEMO_TIME: &str = "14:30";

pub fn is_demo(state: &MuseWorkspaceState) -> bool {
    matches!(&state.bridge_state, BridgeConnectionState::AuthenticatedLive { target_title } if target_title == DEMO_MARKER)
}

pub fn workspace() -> MuseWorkspaceState {
    MuseWorkspaceState {
        identity: AgentIdentity {
            name: "Lumi".into(),
            status_text: "Pronta para apoiar a oficina".into(),
            runtime_state: AgentRuntimeState::Idle,
            vm_awake: Some(true),
            last_vm_wake: Some("Simulado localmente".into()),
            soul_updated: Some("14:00".into()),
            memory_updated: Some("14:00".into()),
        },
        threads: vec![ChatThread {
            id: "demo-thread-oficina".into(),
            title: "Oficina de robótica comunitária".into(),
            kind: "/thread/demo-oficina".into(),
            unread: false,
            messages: vec![
                message(
                    "demo-m1",
                    MessageRole::User,
                    "Participante",
                    "Como organizamos a oficina de robótica?",
                ),
                message(
                    "demo-m2",
                    MessageRole::Assistant,
                    "Lumi",
                    "Vamos preparar kits, estações e uma lista de tarefas.",
                ),
                message(
                    "demo-m3",
                    MessageRole::User,
                    "Participante",
                    "Temos 12 kits e 3 estações. Falta revisar os motores.",
                ),
                message(
                    "demo-m4",
                    MessageRole::Assistant,
                    "Lumi",
                    "Registrei a revisão. A equipe pode testar 4 kits por estação.",
                ),
            ],
        }],
        active_thread_idx: 0,
        unread_activity: true,
        usage: Some(live(UsageReading {
            plan_label: "Cota de demonstração".into(),
            plan_pct: Some(42.0),
            plan_reset: "Renovação ilustrativa".into(),
            bonus_pct: Some(10.0),
            bonus_detail: "10% usados no cenário de exemplo".into(),
            bonus_expiry: "Sem validade real".into(),
        })),
        scheduled_tasks: Some(live(TasksReading {
            total: 3,
            visible: vec![
                ScheduledTask {
                    title: "Conferir kits de robótica".into(),
                    next_run: "15:00".into(),
                    schedule: "Diariamente".into(),
                    cadence: TaskCadence::Daily,
                    high_token_usage: false,
                },
                ScheduledTask {
                    title: "Revisar lista de materiais".into(),
                    next_run: "Segunda, 09:00".into(),
                    schedule: "Semanalmente".into(),
                    cadence: TaskCadence::Weekly,
                    high_token_usage: false,
                },
                ScheduledTask {
                    title: "Resumo da oficina".into(),
                    next_run: "17:00".into(),
                    schedule: "A cada 2 horas".into(),
                    cadence: TaskCadence::Interval,
                    high_token_usage: false,
                },
            ],
        })),
        goals: Some(live(vec![
            AgentGoal {
                title: "Realizar oficina comunitária".into(),
                detail: "Preparar 12 kits e apoiar participantes iniciantes.".into(),
            },
            AgentGoal {
                title: "Reutilizar componentes".into(),
                detail: "Separar motores e sensores em bom estado.".into(),
            },
        ])),
        feed: Some(live(vec![
            ProactiveItem {
                title: "Sugestão: bancada de testes".into(),
                summary: "Uma bancada por grupo ajuda a revisar os 12 kits.".into(),
            },
            ProactiveItem {
                title: "Alerta: motores pendentes".into(),
                summary: "A revisão dos motores ainda está na lista de preparação.".into(),
            },
        ])),
        permissions: Some(live(PermissionCounters {
            connectors: Some(3),
            sites: Some(0),
            spaces: Some(1),
            scheduled_tasks: Some(3),
            direct_network_protocols: Some(0),
        })),
        credentials: Some(live(vec![SavedCredentialDomain {
            domain: "ambiente fictício".into(),
            account_mask: "sem credencial".into(),
        }])),
        connectors: Some(live(vec![
            ConnectorInfo {
                name: "Quadro local de tarefas".into(),
                connected: true,
            },
            ConnectorInfo {
                name: "Agenda da oficina (simulada)".into(),
                connected: true,
            },
            ConnectorInfo {
                name: "Armazenamento demonstrativo".into(),
                connected: false,
            },
        ])),
        devices: Some(live(vec![ConnectedDevice {
            name: "Dispositivo de demonstração".into(),
            detail: "estado simulado localmente".into(),
        }])),
        channels: Some(live(vec![
            MessagingChannel {
                name: "Canal da oficina (simulado)".into(),
                connected: true,
            },
            MessagingChannel {
                name: "Canal de avisos (simulado)".into(),
                connected: false,
            },
        ])),
        notifications: vec![
            notification(
                "demo-alert-1",
                "Revisão necessária",
                "Há motores pendentes de conferência nos kits.",
                NotificationSeverity::SentinelAlert,
                "/feed",
            ),
            notification(
                "demo-alert-2",
                "Preparação atualizada",
                "Os 12 kits foram distribuídos entre 3 estações.",
                NotificationSeverity::Activity,
                "/thread/demo-oficina",
            ),
            notification(
                "demo-alert-3",
                "Tarefa concluída",
                "Lista de materiais organizada para a oficina.",
                NotificationSeverity::CronCompleted,
                "/activity",
            ),
        ],
        bridge_state: BridgeConnectionState::AuthenticatedLive {
            target_title: DEMO_MARKER.into(),
        },
        bridge_logs: vec!["Simulação local. Nenhum comando sai desta janela.".into()],
        cdp_port: 0,
        windows_toast_enabled: false,
        toast_only_critical: false,
    }
}

fn live<T>(value: T) -> Live<T> {
    Live {
        value,
        read_at: DEMO_TIME.into(),
    }
}
fn message(id: &str, role: MessageRole, author: &str, content: &str) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        role,
        author: author.into(),
        timestamp: DEMO_TIME.into(),
        content: content.into(),
        tool_card: None,
    }
}
fn notification(
    id: &str,
    title: &str,
    body: &str,
    severity: NotificationSeverity,
    route: &str,
) -> MuseNotification {
    MuseNotification {
        id: id.into(),
        title: title.into(),
        body: body.into(),
        severity,
        source_route: route.into(),
        timestamp: DEMO_TIME.into(),
        read: false,
        toasted_to_os: false,
    }
}

fn log(state: &mut MuseWorkspaceState, text: impl Into<String>) {
    state.push_log_at(DEMO_TIME, text);
}

/// Aplica comandos apenas ao workspace sintético. Não inicia tarefas ou canais.
pub fn handle(state: &mut MuseWorkspaceState, command: BridgeCommand) {
    if !is_demo(state) {
        return;
    }
    match command {
        BridgeCommand::SendChatMessage { content, .. } => {
            let text = content.trim();
            if text.is_empty() {
                log(state, "Demo: mensagem vazia ignorada.");
                return;
            }
            if let Some(thread) = state.threads.get_mut(state.active_thread_idx) {
                let seq = thread.messages.len() + 1;
                thread.messages.push(message(
                    &format!("demo-local-user-{seq}"),
                    MessageRole::User,
                    "Você",
                    text,
                ));
                thread.messages.push(message(
                    &format!("demo-local-assistant-{seq}"),
                    MessageRole::Assistant,
                    "Lumi",
                    "Recebi sua mensagem nesta demonstração local. Vamos conferir os kits.",
                ));
            }
            log(state, "Demo: mensagem e resposta simuladas localmente.");
        }
        BridgeCommand::NavigateMuseRoute { route } => {
            log(state, format!("Demo: navegação simulada para {route}."))
        }
        BridgeCommand::SyncNow => log(state, "Demo: dados sintéticos já estão atualizados."),
        BridgeCommand::Disconnect => log(
            state,
            "Demo: estado isolado mantido; nenhuma sessão externa estava conectada.",
        ),
        BridgeCommand::LaunchDedicatedAppWindow { .. } => log(
            state,
            "Demo: abrir janela não está disponível neste ambiente local.",
        ),
        BridgeCommand::ConnectExistingCdp { .. } => log(
            state,
            "Demo: conexão CDP desativada; dados permanecem locais.",
        ),
        BridgeCommand::WakeCloudVm => log(
            state,
            "Demo: VM remota não está disponível; estado permanece simulado.",
        ),
        BridgeCommand::RefreshSettings => log(
            state,
            "Demo: configurações exibidas são sintéticas e não podem ser atualizadas externamente.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn workspace_is_deterministic_live_and_coherent() {
        let a = workspace();
        let b = workspace();
        assert!(is_demo(&a));
        assert!(a.bridge_state.is_live());
        assert_eq!(a.identity.name, b.identity.name);
        assert_eq!(
            a.threads[0]
                .messages
                .iter()
                .map(|m| &m.content)
                .collect::<Vec<_>>(),
            b.threads[0]
                .messages
                .iter()
                .map(|m| &m.content)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            a.scheduled_tasks.as_ref().unwrap().value.total as usize,
            a.scheduled_tasks.as_ref().unwrap().value.visible.len()
        );
        assert!(a.threads[0]
            .messages
            .iter()
            .any(|m| m.content.contains("12 kits")));
        assert_eq!(
            a.connectors
                .as_ref()
                .unwrap()
                .value
                .iter()
                .filter(|c| c.connected)
                .count(),
            2
        );
        assert!(a.notifications.iter().all(|n| !n.toasted_to_os));
    }
    #[test]
    fn sending_is_confined_to_local_demo_state() {
        let mut state = workspace();
        let before = state.threads[0].messages.len();
        handle(
            &mut state,
            BridgeCommand::SendChatMessage {
                route: None,
                source: crate::bridge::Source::Composer,
                content: "Quantos kits?".into(),
            },
        );
        let msgs = &state.threads[0].messages;
        assert_eq!(msgs.len(), before + 2);
        assert_eq!(msgs[before].content, "Quantos kits?");
        assert!(msgs[before + 1].content.contains("demonstração local"));
        assert!(state
            .bridge_logs
            .last()
            .unwrap()
            .contains("simuladas localmente"));
    }
    #[test]
    fn unsupported_commands_give_clear_local_feedback() {
        let mut state = workspace();
        handle(&mut state, BridgeCommand::WakeCloudVm);
        assert!(state
            .bridge_logs
            .last()
            .unwrap()
            .contains("não está disponível"));
    }
}
