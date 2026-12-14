use notify_rust::Notification;

/// Dispara uma Toast Notification nativa no Windows e retorna o resultado descritivo.
pub fn dispatch_windows_toast(title: &str, body: &str, critical: bool) -> Result<(), String> {
    let prefix = if critical {
        "[MUSE AI · Ação necessária]"
    } else {
        "[MUSE AI]"
    };
    let summary = format!("{} {}", prefix, title);

    Notification::new()
        .summary(&summary)
        .body(body)
        .appname(crate::ui::welcome::NAME)
        .show()
        .map(|_| ())
        .map_err(|err| format!("Falha ao enviar notificação Windows: {}", err))
}
