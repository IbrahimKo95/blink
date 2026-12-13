//! Configuration et position par compte, dans un dossier temporaire.
//! Un seul test : BLINK_CONFIG_DIR est partagé par tout le processus.

use std::fs;

use blink_core::config::{Config, config_path, load_config, normalize_email, save_config};
use blink_core::instance;
use blink_core::state::{MailboxCursor, forget_cursor, load_state, save_cursor, state_path};

#[test]
fn configuration_etat_et_instance() {
    let dir = std::env::temp_dir().join(format!("blink-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    // SAFETY : un seul test dans ce binaire, aucun autre fil ne lit l'environnement.
    unsafe { std::env::set_var("BLINK_CONFIG_DIR", &dir) };

    // Valeurs par défaut sans fichier
    assert_eq!(load_config().unwrap(), Config::default());

    // Fichier de la première version (camelCase), adresses normalisées
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        config_path(),
        r#"{"accounts":[{"email":" Alice@Example.com "}],"autoCopy":false}"#,
    )
    .unwrap();
    let mut config = load_config().unwrap();
    assert_eq!(config.accounts[0].email, "alice@example.com");
    assert!(!config.auto_copy);
    assert_eq!(config.clear_after_seconds, 60);

    // Ajout sans doublon, sauvegarde sans secret
    assert!(config.add_account("bob@example.org"));
    assert!(!config.add_account("bob@example.org"));
    save_config(&config).unwrap();
    let saved = fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("\"clearAfterSeconds\": 60"));
    assert_eq!(load_config().unwrap(), config);

    // Fichier invalide : erreur lisible
    fs::write(config_path(), "{ pas du json").unwrap();
    assert!(load_config().unwrap_err().to_string().contains("invalide"));
    fs::write(config_path(), r#"{"autoCopy":"oui"}"#).unwrap();
    assert!(load_config().is_err());

    // Adresses
    assert!(normalize_email("pas-une-adresse").is_err());
    assert!(normalize_email("a b@example.com").is_err());

    // Position par compte, compatible avec la première version (uidValidity en chaîne)
    fs::write(
        state_path(),
        r#"{"alice@example.com":{"uidValidity":"7","lastUid":10}}"#,
    )
    .unwrap();
    assert_eq!(
        load_state()["alice@example.com"],
        MailboxCursor {
            uid_validity: 7,
            last_uid: 10
        }
    );
    save_cursor(
        "bob@example.org",
        MailboxCursor {
            uid_validity: 3,
            last_uid: 99,
        },
    )
    .unwrap();
    save_cursor(
        "alice@example.com",
        MailboxCursor {
            uid_validity: 7,
            last_uid: 11,
        },
    )
    .unwrap();
    let state = load_state();
    assert_eq!(state.len(), 2);
    assert_eq!(state["alice@example.com"].last_uid, 11);
    forget_cursor("alice@example.com").unwrap();
    assert_eq!(load_state().keys().collect::<Vec<_>>(), ["bob@example.org"]);

    // Une seule instance
    let first = instance::acquire().unwrap();
    assert!(first.is_some());
    assert!(instance::acquire().unwrap().is_none());
    drop(first);
    assert!(instance::acquire().unwrap().is_some());

    let _ = fs::remove_dir_all(&dir);
}
