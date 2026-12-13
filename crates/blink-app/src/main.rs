//! Blink, application avec icône : surveille les comptes en arrière-plan.
//!
//! Le processus principal n'affiche que l'icône et ne crée jamais de
//! navigateur intégré. Les paramètres et l'historique s'ouvrent dans un
//! processus à part (`blink-app --window <nom>`, voir `windows.rs`), arrêté à
//! la fermeture de la fenêtre : toute sa mémoire est alors rendue.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;
mod window_process;
mod windows;

use std::sync::Arc;

use blink_core::config::load_config;
use blink_core::engine::Engine;
use blink_core::secrets::Keyring;
use blink_core::{instance, log, output};
use tauri::{AppHandle, Manager, RunEvent};

use crate::windows::{Window, Windows};

/// État du processus principal, partagé par le menu et les fenêtres.
pub struct AppState {
    pub engine: Arc<Engine>,
    pub windows: Arc<Windows>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, name] = args.as_slice()
        && flag == "--window"
    {
        if let Some(window) = Window::from_name(name) {
            window_process::run(window);
        }
        return;
    }
    run_tray();
}

fn run_tray() {
    let app = tauri::Builder::default()
        // Deuxième lancement de l'application : on ouvre les paramètres de la
        // première et on s'arrête. Enregistré en premier.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            open_window(app, Window::Settings);
        }))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // Si le verrou est pris malgré le plugin single-instance, c'est
            // `blink start` qui tourne : une seule surveillance à la fois.
            match instance::acquire() {
                Ok(Some(lock)) => {
                    app.manage(lock);
                }
                Ok(None) => {
                    output::notify::notify_text(
                        "Blink tourne déjà",
                        "Arrête « blink start » avant de lancer l'application.",
                    );
                    std::process::exit(0);
                }
                Err(error) => {
                    log::error(format!("verrou d'instance : {error}"));
                    std::process::exit(1);
                }
            }
            let config = load_config().unwrap_or_else(|error| {
                log::error(error.to_string());
                Default::default()
            });
            let engine =
                tauri::async_runtime::block_on(async { Engine::start(config, Arc::new(Keyring)) });
            app.manage(AppState {
                engine: engine.clone(),
                windows: Arc::default(),
            });
            tray::install(app.handle(), &engine)?;
            // Premier lancement sans compte : on ouvre directement les paramètres.
            if engine.snapshot().accounts.is_empty() {
                open_window(app.handle(), Window::Settings);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("démarrage de Blink");

    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(state) = app.try_state::<AppState>()
        {
            state.windows.close_all();
            state.engine.shutdown();
        }
    });
}

/// Ouvre (ou met au premier plan) une fenêtre.
pub fn open_window(app: &AppHandle, window: Window) {
    if let Some(state) = app.try_state::<AppState>() {
        state.windows.open(app, window);
    }
}
