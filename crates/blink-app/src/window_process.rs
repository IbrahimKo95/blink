//! Processus du panneau (`blink-app --panel <vue>`) : affiche la page et relaie
//! ses demandes au processus principal. S'arrête quand le panneau se ferme ou
//! quand le processus principal disparaît.

use std::collections::HashMap;
use std::io::{BufRead, Stdout};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::Value;
use tauri::{
    AppHandle, Emitter, LogicalSize, PhysicalPosition, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tokio::sync::oneshot;

use crate::windows::{Message, Request, View, send};

const LABEL: &str = "panel";
const WIDTH: f64 = 360.0;
const HEIGHT: f64 = 540.0;
/// Écart entre le panneau et les bords de l'écran (hors barre des tâches).
const MARGIN: f64 = 12.0;

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

struct Bridge {
    next_id: AtomicU64,
    pending: Pending,
    out: Mutex<Stdout>,
}

/// Demande au processus principal (comptes, options, codes…).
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

/// Ferme le panneau (clic ailleurs, Échap).
#[tauri::command]
fn close_panel(app: AppHandle) {
    app.exit(0);
}

pub fn run(view: View) {
    let pending: Pending = Arc::default();

    tauri::Builder::default()
        .manage(Bridge {
            next_id: AtomicU64::new(1),
            pending: pending.clone(),
            out: Mutex::new(std::io::stdout()),
        })
        .invoke_handler(tauri::generate_handler![call, close_panel])
        .setup(move |app| {
            // BLINK_PANEL_STAY=1 (développement) : le panneau ne se ferme pas
            // quand il perd le focus, pour l'inspecter ou en faire des captures.
            let stay = if std::env::var_os("BLINK_PANEL_STAY").is_some() {
                "?stay"
            } else {
                ""
            };
            let url = WebviewUrl::App(format!("panel.html{stay}#{}", view.name()).into());
            let panel = WebviewWindowBuilder::new(app, LABEL, url)
                .title("Blink")
                .inner_size(WIDTH, HEIGHT)
                .resizable(false)
                .maximizable(false)
                .minimizable(false)
                .decorations(false)
                .shadow(true)
                .skip_taskbar(true)
                .visible(false)
                .build()?;
            place_near_tray(app.handle(), &panel);
            panel.show()?;
            panel.set_focus()?;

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
                            Ok(Message::Show { view }) => {
                                let _ = handle.emit("navigate", view.name());
                                let _ = panel.show();
                                let _ = panel.set_focus();
                            }
                            Err(_) => {}
                        }
                    }
                    // Le processus principal s'est arrêté : le panneau aussi.
                    handle.exit(0);
                })?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("panneau de Blink");
}

/// Coin inférieur droit de l'écran où se trouve la souris, au-dessus de la
/// barre des tâches. Sous Wayland, c'est le compositeur qui décide.
fn place_near_tray(app: &AppHandle, panel: &WebviewWindow) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|cursor| app.monitor_from_point(cursor.x, cursor.y).ok().flatten())
        .or_else(|| panel.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let size = LogicalSize::new(WIDTH, HEIGHT).to_physical::<i32>(scale);
    let margin = (MARGIN * scale).round() as i32;
    let x = area.position.x + area.size.width as i32 - size.width - margin;
    let y = area.position.y + area.size.height as i32 - size.height - margin;
    let _ = panel.set_position(PhysicalPosition::new(
        x.max(area.position.x),
        y.max(area.position.y),
    ));
}
