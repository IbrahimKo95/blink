//! Interface commune aux fournisseurs de mail (Gmail en IMAP maintenant,
//! Outlook plus tard). La détection et la sortie ne connaissent que ce module.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Notify, mpsc};

use crate::error::Result;
use crate::state::MailboxCursor;

pub mod gmail_imap;

/// Au démarrage et à la reconnexion, seuls les mails récents sont traités.
pub const RECENT_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Mail reçu, gardé en mémoire uniquement.
#[derive(Debug, Clone)]
pub struct IncomingMail {
    /// Compte destinataire.
    pub account: String,
    /// Identifiant stable et unique pour ce compte (anti-doublon).
    pub id: String,
    /// Source RFC 822.
    pub source: Vec<u8>,
}

/// Ce que la source signale pendant la surveillance.
pub struct SourceEvents {
    /// Nouveaux mails à analyser.
    pub mails: mpsc::UnboundedSender<IncomingMail>,
    /// Coupe la connexion en cours : `watch` se termine.
    pub stop: Arc<Notify>,
    /// Appelé une fois la boîte ouverte.
    pub on_ready: Box<dyn Fn() + Send + Sync>,
    /// Appelé quand la position avance (pour la sauvegarder).
    pub on_cursor: Box<dyn Fn(MailboxCursor) + Send + Sync>,
}

pub trait MailSource: Send {
    fn account(&self) -> &str;

    /// Se connecte, envoie les mails reçus depuis moins de 5 minutes, puis
    /// surveille les nouveaux. Se termine (`Ok`) quand la connexion se ferme
    /// (coupure, veille, `stop`), et échoue si la connexion n'aboutit pas.
    fn watch(&mut self, events: &SourceEvents) -> impl Future<Output = Result<()>> + Send;
}
