//! Lecture d'un mail brut (RFC 822), en mémoire uniquement. Indépendant du
//! fournisseur.

use mail_parser::{MessageParser, PartKind};

use super::extract_code::{CodeMatch, extract_code};

/// Mail lu en mémoire. Rien n'est jamais écrit sur le disque.
#[derive(Debug, Clone, Default)]
pub struct MailMessage {
    pub subject: String,
    /// Parties texte brut, vide si le mail n'en a pas.
    pub text: String,
    /// Parties HTML, s'il y en a.
    pub html: Option<String>,
    /// Nom (ou adresse) de l'expéditeur, pour la notification.
    pub from: String,
}

const UNKNOWN_SENDER: &str = "expéditeur inconnu";

/// Lit un mail. `None` si le source n'est pas un mail.
pub fn parse_message(source: &[u8]) -> Option<MailMessage> {
    let message = MessageParser::new().parse(source)?;

    let mut text = String::new();
    for part in message.text_body() {
        if matches!(part.kind(), PartKind::Text)
            && let Some(body) = part.text()
        {
            text.push_str(&body);
            text.push('\n');
        }
    }
    let mut html = String::new();
    for part in message.html_body() {
        if matches!(part.kind(), PartKind::Html)
            && let Some(body) = part.text()
        {
            html.push_str(&body);
            html.push('\n');
        }
    }

    let from = message
        .from()
        .and_then(|list| list.first())
        .and_then(|mailbox| {
            mailbox
                .name()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .or_else(|| mailbox.address())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| UNKNOWN_SENDER.to_owned());

    Some(MailMessage {
        subject: message.subject().unwrap_or_default().to_owned(),
        text,
        html: (!html.trim().is_empty()).then_some(html),
        from,
    })
}

/// Cherche un code dans le sujet et le texte brut, puis dans le HTML converti
/// en texte si le texte brut n'a rien donné.
pub fn detect_in_message(message: &MailMessage) -> Option<CodeMatch> {
    extract_code(&message.subject, &message.text).or_else(|| {
        message
            .html
            .as_deref()
            .and_then(|html| extract_code(&message.subject, &html_to_text(html)))
    })
}

/// HTML en texte : une ligne par bloc, sans liens ni images, sans retour à la
/// ligne automatique.
pub fn html_to_text(html: &str) -> String {
    html2text::config::plain_no_decorate()
        .raw_mode(true)
        .link_footnotes(false)
        .no_link_wrapping()
        .allow_width_overflow()
        .string_from_read(html.as_bytes(), 100_000)
        .unwrap_or_default()
}
