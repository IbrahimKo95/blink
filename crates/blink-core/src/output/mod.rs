//! Copie et notification. Ne dépend pas du fournisseur de mail.

pub mod clipboard;
pub mod notify;

use std::time::Duration;

pub use clipboard::TemporaryClipboard;
pub use notify::CodeNotification;

use crate::config::Config;

/// Code détecté dans un mail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedCode {
    pub code: String,
    /// Expéditeur affiché dans la notification.
    pub from: String,
    /// Compte destinataire.
    pub account: String,
}

/// Copie le code (sauf `autoCopy: false`), puis affiche la notification.
/// Renvoie `true` si le code a été copié.
pub fn deliver(
    detected: &DetectedCode,
    config: &Config,
    clipboard: Option<&TemporaryClipboard>,
    notify: impl FnOnce(&CodeNotification) -> bool,
) -> bool {
    let copied = config.auto_copy
        && clipboard.is_some_and(|c| {
            let clear_after = (config.clear_after_seconds > 0)
                .then(|| Duration::from_secs(config.clear_after_seconds));
            c.copy(&detected.code, clear_after)
        });
    notify(&CodeNotification {
        code: detected.code.clone(),
        from: detected.from.clone(),
        account: detected.account.clone(),
        copied,
    });
    copied
}
