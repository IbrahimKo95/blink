//! `blink` : ligne de commande de Blink.

use std::process::ExitCode;
use std::sync::Arc;

use blink_core::config::{config_path, load_config, normalize_email, save_config};
use blink_core::detect::{detect_in_message, parse_message};
use blink_core::engine::Engine;
use blink_core::error::Error;
use blink_core::secrets::{Keyring, SecretStore, normalize_app_password};
use blink_core::sources::gmail_imap::GmailImap;
use blink_core::state::forget_cursor;
use blink_core::{instance, log, output};

fn usage() -> String {
    format!(
        "Blink : copie les codes de vérification reçus par mail.

Utilisation :
  blink add <email>          Ajoute un compte Gmail (mot de passe d'application)
  blink list                 Liste les comptes
  blink remove <email>       Supprime le compte et son secret
  blink start                Surveille tous les comptes (sans icône)
  blink test <fichier.eml>   Affiche le code détecté dans un mail enregistré

Configuration : {}",
        config_path().display()
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    let argument = args.get(1).map(String::as_str);

    let result = match (command, argument) {
        (None | Some("help" | "-h" | "--help"), _) => {
            println!("{}", usage());
            Ok(if command.is_none() { 1 } else { 0 })
        }
        (Some("add"), Some(email)) => add(email),
        (Some("list"), _) => list(),
        (Some("remove"), Some(email)) => remove(email),
        (Some("start"), _) => start(),
        (Some("test"), Some(file)) => test(file),
        (Some(cmd @ ("add" | "remove" | "test")), None) => {
            eprintln!(
                "Argument manquant. Utilisation : blink {cmd} <{}>",
                if cmd == "test" {
                    "fichier.eml"
                } else {
                    "email"
                }
            );
            Ok(1)
        }
        (Some(other), _) => {
            eprintln!("Commande inconnue : {other}\n\n{}", usage());
            Ok(1)
        }
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            log::error(error.to_string());
            ExitCode::from(1)
        }
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime tokio")
}

fn add(email: &str) -> Result<u8, Error> {
    let email = normalize_email(email)?;
    let password =
        rpassword::prompt_password(format!("Mot de passe d'application pour {email} : "))?;
    let password = normalize_app_password(&password);
    if password.is_empty() {
        eprintln!("Compte non enregistré : mot de passe vide.");
        return Ok(1);
    }

    eprintln!("Test de la connexion…");
    match runtime().block_on(GmailImap::verify(&email, &password)) {
        Ok(()) => {}
        Err(Error::AuthenticationFailed) => {
            eprintln!(
                "Compte non enregistré : Gmail refuse la connexion. Vérifie le mot de passe d'application \
                 (pas ton mot de passe Google) et que la validation en deux étapes est active."
            );
            return Ok(1);
        }
        Err(error) => {
            eprintln!("Compte non enregistré : {error}");
            return Ok(1);
        }
    }

    let mut config = load_config()?;
    Keyring.set(&email, &password)?;
    if config.add_account(&email) {
        save_config(&config)?;
        println!("Compte ajouté : {email}");
    } else {
        println!("Mot de passe mis à jour pour {email}");
    }
    Ok(0)
}

fn list() -> Result<u8, Error> {
    let config = load_config()?;
    if config.accounts.is_empty() {
        println!("Aucun compte. Ajoute-en un avec : blink add <email>");
        return Ok(0);
    }
    for account in &config.accounts {
        match Keyring.get(&account.email) {
            Ok(Some(_)) => println!("{}", account.email),
            Ok(None) => println!(
                "{}  (mot de passe absent du trousseau : relance blink add)",
                account.email
            ),
            Err(error) => println!("{}  ({error})", account.email),
        }
    }
    Ok(0)
}

fn remove(email: &str) -> Result<u8, Error> {
    let email = normalize_email(email)?;
    let mut config = load_config()?;
    let removed_from_config = config.remove_account(&email);
    if removed_from_config {
        save_config(&config)?;
    }
    let removed_secret = Keyring.delete(&email)?;
    forget_cursor(&email)?;
    if !removed_from_config && !removed_secret {
        eprintln!("Aucun compte {email}.");
        return Ok(1);
    }
    println!("Compte supprimé : {email}");
    Ok(0)
}

fn test(file: &str) -> Result<u8, Error> {
    let source = std::fs::read(file)?;
    let Some(message) = parse_message(&source) else {
        eprintln!("{file} n'est pas un mail lisible.");
        return Ok(1);
    };
    match detect_in_message(&message) {
        Some(found) => {
            println!(
                "Code détecté : {} (confiance {}/100)",
                found.code, found.score
            );
            Ok(0)
        }
        None => {
            println!("Aucun code détecté.");
            Ok(2)
        }
    }
}

fn start() -> Result<u8, Error> {
    let config = load_config()?;
    if config.accounts.is_empty() {
        eprintln!("Aucun compte. Ajoute-en un avec : blink add <email>");
        return Ok(1);
    }
    let Some(_lock) = instance::acquire()? else {
        eprintln!("Blink tourne déjà (application ou blink start).");
        return Ok(1);
    };
    if !output::notify::notification_daemon_available() {
        log::warn("aucun démon de notifications (installe mako, dunst ou swaync)");
    }

    let accounts = config.accounts.len();
    runtime().block_on(async move {
        let engine = Engine::start(config, Arc::new(Keyring));
        log::info(format!(
            "surveillance de {accounts} compte(s), Ctrl+C pour arrêter"
        ));
        let _ = tokio::signal::ctrl_c().await;
        log::info("arrêt");
        engine.shutdown();
    });
    Ok(0)
}
