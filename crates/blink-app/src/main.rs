//! Blink, application avec icône : surveille les comptes en arrière-plan.
//!
//! Le processus principal n'affiche que l'icône et ne crée jamais de
//! navigateur intégré. Le panneau s'ouvre dans un processus à part
//! (`blink-app --panel <vue>`, voir `windows.rs`), arrêté à sa fermeture :
//! toute sa mémoire est alors rendue.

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

use crate::windows::{Panel, View};

/// État du processus principal, partagé par le menu et le panneau.
pub struct AppState {
    pub engine: Arc<Engine>,
    pub panel: Arc<Panel>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, name] = args.as_slice()
        && flag == "--panel"
    {
        if let Some(view) = View::from_name(name) {
            window_process::run(view);
        }
        return;
    }
    run_tray();
}

fn run_tray() {
    let app = tauri::Builder::default()
        // Deuxième lancement de l'application : on ouvre le panneau de la
        // première et on s'arrête. Enregistré en premier.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_panel(app, View::Home);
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
                panel: Arc::default(),
            });
            tray::install(app.handle(), &engine)?;
            // Premier lancement sans compte : on propose tout de suite d'en ajouter un.
            if engine.snapshot().accounts.is_empty() {
                show_panel(app.handle(), View::Add);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("démarrage de Blink");

    app.run(|app, event| {
        if let RunEvent::Exit = event
            && let Some(state) = app.try_state::<AppState>()
        {
            state.panel.close();
            state.engine.shutdown();
        }
    });
}

/// Ouvre le panneau sur une vue (ou y navigue s'il est ouvert).
pub fn show_panel(app: &AppHandle, view: View) {
    if let Some(state) = app.try_state::<AppState>() {
        state.panel.show(app, view);
    }
}
