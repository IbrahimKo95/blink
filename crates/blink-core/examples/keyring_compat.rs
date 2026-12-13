//! Vérifie que les comptes enregistrés sont lisibles dans le trousseau
//! (affiche seulement oui/non, jamais le secret).
use blink_core::config::load_config;
use blink_core::secrets::{Keyring, SecretStore};

fn main() {
    for account in load_config().expect("config").accounts {
        let found = Keyring.get(&account.email).map(|p| p.is_some());
        println!("{} : secret lisible = {found:?}", account.email);
    }
}
