//! Demandes des fenêtres, traitées dans le processus principal. Un mot de passe
//! reçu part directement au trousseau : il n'est jamais renvoyé à la fenêtre
//! ni journalisé.

use blink_core::config::{load_config, normalize_email, save_config};
use blink_core::engine::AccountState;
use blink_core::error::Error;
use blink_core::secrets::{Keyring, SecretStore, normalize_app_password};
use blink_core::sources::gmail_imap::GmailImap;
use blink_core::state::forget_cursor;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

use crate::AppState;
use crate::tray::{clock, describe, mask};

const APP_PASSWORDS_URL: &str = "https://myaccount.google.com/apppasswords";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiState {
    version: &'static str,
    accounts: Vec<UiAccount>,
    paused: bool,
    auto_copy: bool,
    clear_after_seconds: u64,
    autostart: bool,
    history: Vec<UiHistoryEntry>,
}

#[derive(Serialize)]
struct UiAccount {
    email: String,
    /// connected, connecting, retrying, error, paused
    status: &'static str,
    detail: String,
}

#[derive(Serialize)]
struct UiHistoryEntry {
    masked: String,
    from: String,
    account: String,
    time: String,
}

#[derive(Deserialize)]
struct EmailArgs {
    email: String,
}

#[derive(Deserialize)]
struct AddAccountArgs {
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OptionsArgs {
    auto_copy: bool,
    clear_after_seconds: u64,
}

#[derive(Deserialize)]
struct AutostartArgs {
    enabled: bool,
}

#[derive(Deserialize)]
struct PausedArgs {
    paused: bool,
}

#[derive(Deserialize)]
struct IndexArgs {
    index: usize,
}

fn args<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|_| "Demande invalide.".to_owned())
}

fn json(value: impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}

/// Traite une demande d'une fenêtre.
pub async fn handle(app: &AppHandle, command: &str, value: Value) -> Result<Value, String> {
    match command {
        "get_state" => json(get_state(app)?),
        "add_account" => json(add_account(app, args(value)?).await?),
        "remove_account" => json(remove_account(app, args(value)?)?),
        "set_options" => json(set_options(app, args(value)?)?),
        "set_autostart" => json(set_autostart(app, args(value)?)?),
        "copy_history" => {
            let IndexArgs { index } = args(value)?;
            json(app.state::<AppState>().engine.copy_again(index))
        }
        "set_paused" => {
            let PausedArgs { paused } = args(value)?;
            let engine = &app.state::<AppState>().engine;
            if paused {
                engine.pause()
            } else {
                engine.resume()
            }
            json(())
        }
        "quit" => {
            app.exit(0);
            json(())
        }
        "open_app_passwords" => json(
            app.opener()
                .open_url(APP_PASSWORDS_URL, None::<&str>)
                .map_err(|_| "Navigateur introuvable.".to_owned())?,
        ),
        _ => Err("Demande inconnue.".into()),
    }
}

fn get_state(app: &AppHandle) -> Result<UiState, String> {
    let config = load_config().map_err(|e| e.to_string())?;
    let snapshot = app.state::<AppState>().engine.snapshot();
    let accounts = config
        .accounts
        .iter()
        .map(|account| {
            let current = snapshot
                .accounts
                .iter()
                .find(|a| a.email == account.email)
                .map(|a| &a.state);
            let status = match current {
                Some(AccountState::Connected) => "connected",
                Some(AccountState::Retrying { .. }) => "retrying",
                Some(AccountState::Error(_)) => "error",
                Some(AccountState::Paused) => "paused",
                Some(AccountState::Connecting) | None => "connecting",
            };
            UiAccount {
                email: account.email.clone(),
                status,
                detail: current.map(describe).unwrap_or_else(|| "connexion…".into()),
            }
        })
        .collect();
    let history = snapshot
        .history
        .iter()
        .map(|entry| UiHistoryEntry {
            masked: mask(&entry.code),
            from: entry.from.clone(),
            account: entry.account.clone(),
            time: clock(entry.received_at),
        })
        .collect();
    Ok(UiState {
        version: env!("CARGO_PKG_VERSION"),
        accounts,
        paused: snapshot.paused,
        auto_copy: config.auto_copy,
        clear_after_seconds: config.clear_after_seconds,
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        history,
    })
}

/// Teste la connexion, puis enregistre le mot de passe et le compte.
async fn add_account(
    app: &AppHandle,
    AddAccountArgs { email, password }: AddAccountArgs,
) -> Result<String, String> {
    let email = normalize_email(&email).map_err(|e| e.to_string())?;
    let password = normalize_app_password(&password);
    if password.is_empty() {
        return Err("Mot de passe vide.".into());
    }

    GmailImap::verify(&email, &password)
        .await
        .map_err(|error| match error {
            Error::AuthenticationFailed => {
                "Gmail refuse la connexion. Utilise un mot de passe d'application (pas ton mot de \
                                        passe Google), avec la validation en deux étapes active."
                    .to_owned()
            }
            other => format!("Connexion impossible : {other}"),
        })?;

    let engine = &app.state::<AppState>().engine;
    let mut config = load_config().map_err(|e| e.to_string())?;
    Keyring.set(&email, &password).map_err(|e| e.to_string())?;
    if config.add_account(&email) {
        save_config(&config).map_err(|e| e.to_string())?;
        engine.apply_config(config);
        Ok(format!("Compte ajouté : {email}"))
    } else {
        engine.restart_account(&email);
        Ok(format!("Mot de passe mis à jour pour {email}"))
    }
}

fn remove_account(app: &AppHandle, EmailArgs { email }: EmailArgs) -> Result<(), String> {
    let email = normalize_email(&email).map_err(|e| e.to_string())?;
    let mut config = load_config().map_err(|e| e.to_string())?;
    if config.remove_account(&email) {
        save_config(&config).map_err(|e| e.to_string())?;
    }
    Keyring.delete(&email).map_err(|e| e.to_string())?;
    let _ = forget_cursor(&email);
    app.state::<AppState>().engine.apply_config(config);
    Ok(())
}

fn set_options(app: &AppHandle, options: OptionsArgs) -> Result<(), String> {
    let mut config = load_config().map_err(|e| e.to_string())?;
    config.auto_copy = options.auto_copy;
    config.clear_after_seconds = options.clear_after_seconds.min(3600);
    save_config(&config).map_err(|e| e.to_string())?;
    app.state::<AppState>().engine.apply_config(config);
    Ok(())
}

fn set_autostart(app: &AppHandle, AutostartArgs { enabled }: AutostartArgs) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|_| "Impossible de modifier le lancement automatique.".to_owned())
}
