//! Panneau de Blink, dans un processus à part.
//!
//! Le navigateur intégré (WebView2, WebKitGTK) garde ses processus tant que
//! l'application qui l'a créé tourne : quelques centaines de Mo. Le panneau est
//! donc un processus `blink-app --panel <vue>` qui s'arrête à sa fermeture.
//!
//! Ce processus n'a ni compte ni secret : il transmet chaque demande au
//! processus principal par sa sortie standard et reçoit la réponse sur son
//! entrée standard, une ligne JSON par message.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use blink_core::log;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use crate::commands;

/// Vue affichée à l'ouverture du panneau.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum View {
    Home,
    Settings,
    Add,
}

impl View {
    pub fn name(self) -> &'static str {
        match self {
            View::Home => "home",
            View::Settings => "settings",
            View::Add => "add",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "home" => Some(View::Home),
            "settings" => Some(View::Settings),
            "add" => Some(View::Add),
            _ => None,
        }
    }
}

/// Demande du panneau au processus principal.
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    pub command: String,
    #[serde(default)]
    pub args: Value,
}

/// Message du processus principal au panneau.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Message {
    Reply {
        id: u64,
        result: Result<Value, String>,
    },
    StateChanged,
    Show {
        view: View,
    },
}

/// Un clic sur l'icône juste après la fermeture du panneau (qui se ferme quand
/// il perd le focus, donc au moment du clic) ne le rouvre pas.
const REOPEN_GUARD: Duration = Duration::from_millis(400);

struct OpenPanel {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Child>>,
}

/// Panneau ouvert ou non, côté processus principal.
#[derive(Default)]
pub struct Panel {
    open: Mutex<Option<OpenPanel>>,
    closed_at: Mutex<Option<Instant>>,
}

impl Panel {
    /// Clic sur l'icône : ouvre le panneau, ou le ramène devant s'il est caché.
    pub fn toggle(self: &Arc<Self>, app: &AppHandle) {
        let recently_closed = self
            .closed_at
            .lock()
            .expect("panneau")
            .is_some_and(|at| at.elapsed() < REOPEN_GUARD);
        if recently_closed && self.open.lock().expect("panneau").is_none() {
            return;
        }
        self.show(app, View::Home);
    }

    /// Ouvre le panneau sur une vue, ou y navigue s'il est déjà ouvert.
    pub fn show(self: &Arc<Self>, app: &AppHandle, view: View) {
        let mut open = self.open.lock().expect("panneau");
        if let Some(existing) = open.as_ref() {
            send(&existing.stdin, &Message::Show { view });
            return;
        }

        let mut child = match spawn(view) {
            Ok(child) => child,
            Err(error) => {
                log::error(format!("ouverture du panneau : {error}"));
                return;
            }
        };
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return;
        };
        let stdin = Arc::new(Mutex::new(stdin));
        let child = Arc::new(Mutex::new(child));
        *open = Some(OpenPanel {
            stdin: stdin.clone(),
            child: child.clone(),
        });
        drop(open);

        let panel = self.clone();
        let app = app.clone();
        thread::Builder::new()
            .name("blink-panneau".into())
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
                // Panneau fermé : son processus se termine.
                let _ = child.lock().expect("processus").wait();
                let mut open = panel.open.lock().expect("panneau");
                if open.as_ref().is_some_and(|p| Arc::ptr_eq(&p.child, &child)) {
                    *open = None;
                    *panel.closed_at.lock().expect("panneau") = Some(Instant::now());
                }
            })
            .expect("fil du panneau");
    }

    /// Prévient le panneau ouvert d'un changement d'état.
    pub fn state_changed(&self) {
        if let Some(panel) = self.open.lock().expect("panneau").as_ref() {
            send(&panel.stdin, &Message::StateChanged);
        }
    }

    /// Ferme le panneau (à la sortie de Blink).
    pub fn close(&self) {
        if let Some(panel) = self.open.lock().expect("panneau").take() {
            let _ = panel.child.lock().expect("processus").kill();
        }
    }
}

fn spawn(view: View) -> std::io::Result<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--panel", view.name()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
        // Windows ne laisse pas un nouveau processus passer au premier plan :
        // on lui transmet le droit que le clic sur l'icône vient de nous donner.
        // SAFETY : simple appel système sans pointeur.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
                windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY,
            );
        }
    }
    command.spawn()
}

/// Écrit un message d'une ligne. Un panneau fermé entre-temps est ignoré.
pub fn send<W: Write>(out: &Mutex<W>, message: &impl Serialize) {
    let Ok(mut line) = serde_json::to_vec(message) else {
        return;
    };
    line.push(b'\n');
    let mut out = out.lock().expect("sortie");
    let _ = out.write_all(&line).and_then(|()| out.flush());
}
