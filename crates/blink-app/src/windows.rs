//! Fenêtres dans un processus à part.
//!
//! Le navigateur intégré (WebView2, WebKitGTK) garde ses processus tant que
//! l'application qui l'a créé tourne : quelques centaines de Mo après la
//! première ouverture des paramètres. Chaque fenêtre est donc un processus
//! `blink-app --window <nom>` qui s'arrête à sa fermeture.
//!
//! Le processus de la fenêtre n'a ni compte ni secret : il transmet chaque
//! demande au processus principal par son entrée standard et reçoit la réponse
//! sur sa sortie standard, une ligne JSON par message.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use blink_core::log;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use crate::commands;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Window {
    Settings,
    History,
}

impl Window {
    pub fn name(self) -> &'static str {
        match self {
            Window::Settings => "settings",
            Window::History => "history",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "settings" => Some(Window::Settings),
            "history" => Some(Window::History),
            _ => None,
        }
    }
}

/// Demande de la fenêtre au processus principal.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

/// Message du processus principal à la fenêtre.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Message {
    Reply {
        id: u64,
        result: Result<Value, String>,
    },
    StateChanged,
    Focus,
}

struct OpenWindow {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Child>>,
}

/// Fenêtres ouvertes, côté processus principal.
#[derive(Default)]
pub struct Windows {
    open: Mutex<HashMap<Window, OpenWindow>>,
}

impl Windows {
    /// Ouvre la fenêtre, ou la met au premier plan si elle l'est déjà.
    pub fn open(self: &Arc<Self>, app: &AppHandle, window: Window) {
        let mut open = self.open.lock().expect("fenêtres");
        if let Some(existing) = open.get(&window) {
            send(&existing.stdin, &Message::Focus);
            return;
        }

        let mut child = match spawn(window) {
            Ok(child) => child,
            Err(error) => {
                log::error(format!("ouverture de la fenêtre : {error}"));
                return;
            }
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return;
        };
        let stdin = Arc::new(Mutex::new(stdin));
        let child = Arc::new(Mutex::new(child));
        open.insert(
            window,
            OpenWindow {
                stdin: stdin.clone(),
                child: child.clone(),
            },
        );
        drop(open);

        let windows = self.clone();
        let app = app.clone();
        thread::Builder::new()
            .name(format!("blink-fenetre-{}", window.name()))
            .spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let Ok(line) = line else { break };
                    let Ok(request) = serde_json::from_str::<Request>(&line) else {
                        continue;
                    };
                    let (app, stdin) = (app.clone(), stdin.clone());
                    tauri::async_runtime::spawn(async move {
                        let result = commands::handle(&app, &request.command, request.args).await;
                        send(
                            &stdin,
                            &Message::Reply {
                                id: request.id,
                                result,
                            },
                        );
                    });
                }
                // Fenêtre fermée : le processus se termine.
                let _ = child.lock().expect("processus").wait();
                let mut open = windows.open.lock().expect("fenêtres");
                if open
                    .get(&window)
                    .is_some_and(|w| Arc::ptr_eq(&w.child, &child))
                {
                    open.remove(&window);
                }
            })
            .expect("fil de fenêtre");
    }

    /// Prévient les fenêtres ouvertes d'un changement d'état.
    pub fn state_changed(&self) {
        for window in self.open.lock().expect("fenêtres").values() {
            send(&window.stdin, &Message::StateChanged);
        }
    }

    /// Ferme toutes les fenêtres (à la sortie de Blink).
    pub fn close_all(&self) {
        for (_, window) in self.open.lock().expect("fenêtres").drain() {
            let _ = window.child.lock().expect("processus").kill();
        }
    }
}

fn spawn(window: Window) -> std::io::Result<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--window", window.name()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Écrit un message d'une ligne. Une fenêtre fermée entre-temps est ignorée.
pub fn send<W: Write>(out: &Mutex<W>, message: &impl Serialize) {
    let Ok(mut line) = serde_json::to_vec(message) else {
        return;
    };
    line.push(b'\n');
    let mut out = out.lock().expect("sortie");
    let _ = out.write_all(&line).and_then(|()| out.flush());
}
