//! Mots de passe d'application, rangés uniquement dans le trousseau du système :
//! Gestionnaire d'identification sur Windows, Secret Service (gnome-keyring,
//! KeePassXC…) sur Linux. Jamais dans un fichier, jamais dans les logs.
//!
//! Format Windows : cible `<email>.blink`, le même que la première version de
//! Blink : les comptes déjà enregistrés restent lisibles.

use std::sync::OnceLock;

use keyring_core::{Entry, Error as KeyringError};

use crate::error::{Error, Result};

const SERVICE: &str = "blink";

pub trait SecretStore: Send + Sync {
    fn get(&self, email: &str) -> Result<Option<String>>;
    fn set(&self, email: &str, password: &str) -> Result<()>;
    /// `true` si un secret a été supprimé.
    fn delete(&self, email: &str) -> Result<bool>;
}

/// Trousseau du système.
pub struct Keyring;

impl SecretStore for Keyring {
    fn get(&self, email: &str) -> Result<Option<String>> {
        match entry(email)?.get_password() {
            Ok(password) => Ok(Some(password)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(e) => Err(keyring_error(e)),
        }
    }

    fn set(&self, email: &str, password: &str) -> Result<()> {
        entry(email)?.set_password(password).map_err(keyring_error)
    }

    fn delete(&self, email: &str) -> Result<bool> {
        match entry(email)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(KeyringError::NoEntry) => Ok(false),
            Err(e) => Err(keyring_error(e)),
        }
    }
}

fn entry(email: &str) -> Result<Entry> {
    init_store()?;
    Entry::new(SERVICE, email).map_err(keyring_error)
}

/// Choisit le magasin du système une seule fois.
fn init_store() -> Result<()> {
    static INIT: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| {
        #[cfg(windows)]
        let store = windows_native_keyring_store::Store::new();
        #[cfg(target_os = "linux")]
        let store = zbus_secret_service_keyring_store::Store::new();
        #[cfg(not(any(windows, target_os = "linux")))]
        let store: keyring_core::Result<std::sync::Arc<keyring_core::CredentialStore>> = Err(
            KeyringError::NotSupportedByStore("système non pris en charge".into()),
        );

        match store {
            Ok(store) => {
                keyring_core::set_default_store(store);
                Ok(())
            }
            Err(_) if cfg!(target_os = "linux") => Err(
                "Secret Service indisponible : installe et lance gnome-keyring (ou KeePassXC)"
                    .into(),
            ),
            Err(e) => Err(describe(&e)),
        }
    })
    .clone()
    .map_err(Error::Keyring)
}

fn keyring_error(error: KeyringError) -> Error {
    Error::Keyring(describe(&error))
}

fn describe(error: &KeyringError) -> String {
    match error {
        KeyringError::NoStorageAccess(_) => "accès refusé (trousseau verrouillé ?)".into(),
        KeyringError::PlatformFailure(_) => "erreur du système".into(),
        KeyringError::NoEntry => "aucun secret".into(),
        KeyringError::Ambiguous(_) => "plusieurs secrets pour ce compte".into(),
        _ => "erreur inattendue".into(),
    }
}

/// Les mots de passe d'application Google s'affichent par blocs : « abcd efgh ijkl mnop ».
pub fn normalize_app_password(password: &str) -> String {
    password.chars().filter(|c| !c.is_whitespace()).collect()
}
