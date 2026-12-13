//! Dernier UID traité par compte, pour ne jamais retraiter un mail après un
//! redémarrage. Ne contient que des numéros : aucun contenu de mail.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::config::{config_dir, write_json_atomic};
use crate::error::Result;

/// Position de lecture d'une boîte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailboxCursor {
    #[serde(with = "string_u32")]
    pub uid_validity: u32,
    pub last_uid: u32,
}

pub type State = BTreeMap<String, MailboxCursor>;

pub fn state_path() -> PathBuf {
    config_dir().join("state.json")
}

/// Fichier absent ou abîmé : on repart de zéro (fenêtre de 5 minutes).
pub fn load_state() -> State {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Les comptes écrivent depuis plusieurs tâches : une écriture à la fois.
static WRITE: Mutex<()> = Mutex::new(());

/// Sauvegarde la position d'un compte sans écraser les autres.
pub fn save_cursor(email: &str, cursor: MailboxCursor) -> Result<()> {
    let _guard = WRITE.lock().unwrap_or_else(|p| p.into_inner());
    let mut state = load_state();
    state.insert(email.to_owned(), cursor);
    write_json_atomic(&state_path(), &state)
}

pub fn forget_cursor(email: &str) -> Result<()> {
    let _guard = WRITE.lock().unwrap_or_else(|p| p.into_inner());
    let mut state = load_state();
    if state.remove(email).is_some() {
        write_json_atomic(&state_path(), &state)?;
    }
    Ok(())
}

/// UIDVALIDITY en chaîne dans le fichier, comme la première version de Blink.
mod string_u32 {
    use serde::{Deserialize, Deserializer, Serializer, de};

    pub fn serialize<S: Serializer>(value: &u32, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&value.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Text(String),
            Number(u32),
        }
        match Value::deserialize(deserializer)? {
            Value::Text(text) => text.parse().map_err(de::Error::custom),
            Value::Number(n) => Ok(n),
        }
    }
}
