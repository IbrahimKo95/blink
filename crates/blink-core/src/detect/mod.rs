//! Détection des codes : ne dépend jamais du fournisseur de mail.

mod extract_code;
mod message;

pub use extract_code::{CodeMatch, THRESHOLD, extract_code, normalize};
pub use message::{MailMessage, detect_in_message, html_to_text, parse_message};
