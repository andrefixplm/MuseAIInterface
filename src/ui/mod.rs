pub mod hud_header;
pub mod theme;
pub mod views;
pub mod welcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveNavTab {
    Home,
    About,
    CommandCenter,
    SentinelApprovals,
    CronsAndGoals,
    ConnectorsMatrix,
    IdentityAndVm,
    NotificationsCenter,
}

impl ActiveNavTab {
    pub fn all() -> [Self; 6] {
        [
            Self::CommandCenter,
            Self::SentinelApprovals,
            Self::CronsAndGoals,
            Self::ConnectorsMatrix,
            Self::IdentityAndVm,
            Self::NotificationsCenter,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Home => "Início",
            Self::About => "Sobre",
            Self::CommandCenter => "Conversa",
            Self::SentinelApprovals => "Aprovações",
            Self::CronsAndGoals => "Tarefas e metas",
            Self::ConnectorsMatrix => "Conectores",
            Self::IdentityAndVm => "Agente e uso",
            Self::NotificationsCenter => "Avisos",
        }
    }
}
