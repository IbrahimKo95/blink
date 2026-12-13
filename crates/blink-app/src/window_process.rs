//! Processus d'une fenêtre (`blink-app --window <nom>`) : affiche la page et
//! relaie ses demandes au processus principal. S'arrête quand la fenêtre se
//! ferme ou quand le processus principal disparaît.

use std::collections::HashMap;
use std::io::{BufRead, Stdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::Value;
use tauri::{Emitter, State, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

use crate::windows::{Message, Request, Window, send};

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

struct Bridge {
    next_id: AtomicU64,
    pending: Pending,
    out: Mutex<Stdout>,
}

/// Seule commande de la fenêtre : tout passe par le processus principal.
#[tauri::command]
async fn call(
    command: String,
    args: Option<Value>,
    bridge: State<'_, Bridge>,
) -> Result<Value, String> {
    let id = bridge.next_id.fetch_add(1, Ordering::Relaxed);
    let (reply, response) = oneshot::channel();
    bridge.pending.lock().expect("demandes").insert(id, reply);
    send(
        &bridge.out,
        &Request {
            id,
            command,
            args: args.unwrap_or(Value::Null),
        },
    );
    response
        .await
        .map_err(|_| "Blink ne répond plus.".to_owned())?
}

pub fn run(window: Window) {
    let (title, page, size) = match window {
        Window::Settings => ("Blink : paramètres", "settings.html", (520.0, 680.0)),
        Window::History => ("Blink : derniers codes", "history.html", (440.0, 520.0)),
    };
    let pending: Pending = Arc::default();

    tauri::Builder::default()
        .manage(Bridge {
            next_id: AtomicU64::new(1),
            pending: pending.clone(),
            out: Mutex::new(std::io::stdout()),
        })
        .invoke_handler(tauri::generate_handler![call])
        .setup(move |app| {
            let webview =
                WebviewWindowBuilder::new(app, window.name(), WebviewUrl::App(page.into()))
                    .title(title)
                    .inner_size(size.0, size.1)
                    .min_inner_size(380.0, 360.0)
                    .center()
                    .focused(true)
                    .build()?;

            let handle = app.handle().clone();
            thread::Builder::new()
                .name("blink-relais".into())
                .spawn(move || {
                    for line in std::io::stdin().lock().lines() {
                        let Ok(line) = line else { break };
                        match serde_json::from_str::<Message>(&line) {
                            Ok(Message::Reply { id, result }) => {
                                if let Some(reply) = pending.lock().expect("demandes").remove(&id) {
                                    let _ = reply.send(result);
                                }
                            }
                            Ok(Message::StateChanged) => {
                                let _ = handle.emit("state-changed", ());
                            }
                            Ok(Message::Focus) => {
                                let _ = webview.unminimize();
                                let _ = webview.show();
                                let _ = webview.set_focus();
                            }
                            Err(_) => {}
                        }
                    }
                    // Le processus principal s'est arrêté : la fenêtre aussi.
                    handle.exit(0);
                })?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("fenêtre de Blink");
}
