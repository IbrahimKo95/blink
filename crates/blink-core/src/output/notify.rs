//! Notification système : toast Windows, D-Bus (libnotify) sur Linux.

/// Contenu d'une notification de code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeNotification {
    pub code: String,
    pub from: String,
    pub account: String,
    pub copied: bool,
}

pub fn notify(notification: &CodeNotification) -> bool {
    let title = if notification.copied {
        format!("Code {} copié", notification.code)
    } else {
        format!("Code {}", notification.code)
    };
    notify_rust::Notification::new()
        .appname("Blink")
        .summary(&title)
        .body(&format!(
            "De : {}\nPour : {}",
            notification.from, notification.account
        ))
        .show()
        .is_ok()
}

/// Sur Linux, vérifie qu'un démon de notifications répond (mako, dunst, swaync…).
#[cfg(target_os = "linux")]
pub fn notification_daemon_available() -> bool {
    notify_rust::get_server_information().is_ok()
}

#[cfg(not(target_os = "linux"))]
pub fn notification_daemon_available() -> bool {
    true
}

/// Notification de texte simple (messages de l'application).
pub fn notify_text(title: &str, body: &str) -> bool {
    notify_rust::Notification::new()
        .appname("Blink")
        .summary(title)
        .body(body)
        .show()
        .is_ok()
}
