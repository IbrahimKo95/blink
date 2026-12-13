//! Presse-papiers temporaire : copie un code, puis l'efface après un délai
//! seulement s'il contient encore ce code.
//!
//! Le presse-papiers vit dans un fil dédié : sur Linux, c'est ce fil qui sert
//! le contenu aux autres applications tant que Blink tourne.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

/// Accès au presse-papiers du système, remplaçable dans les tests.
pub trait ClipboardBackend: Send + 'static {
    fn read(&mut self) -> Option<String>;
    fn write(&mut self, text: &str) -> bool;
    fn clear(&mut self) -> bool;
}

/// Presse-papiers du système (Windows, Wayland, X11).
pub struct SystemClipboard(arboard::Clipboard);

impl SystemClipboard {
    pub fn new() -> Option<Self> {
        arboard::Clipboard::new().ok().map(Self)
    }
}

impl ClipboardBackend for SystemClipboard {
    fn read(&mut self) -> Option<String> {
        self.0.get_text().ok()
    }

    fn write(&mut self, text: &str) -> bool {
        self.0.set_text(text).is_ok()
    }

    fn clear(&mut self) -> bool {
        self.0.clear().is_ok()
    }
}

enum Command {
    Copy {
        code: String,
        clear_after: Option<Duration>,
        done: Sender<bool>,
    },
    ClearNow {
        done: Sender<()>,
    },
}

/// Poignée vers le fil du presse-papiers.
#[derive(Clone)]
pub struct TemporaryClipboard {
    commands: Sender<Command>,
}

impl TemporaryClipboard {
    /// Démarre le fil avec le presse-papiers du système. `None` s'il est indisponible.
    pub fn system() -> Option<Self> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let (commands, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("blink-presse-papiers".into())
            .spawn(move || match SystemClipboard::new() {
                Some(backend) => {
                    let _ = ready_tx.send(true);
                    run(backend, receiver);
                }
                None => {
                    let _ = ready_tx.send(false);
                }
            })
            .ok()?;
        ready_rx.recv().ok()?.then_some(Self { commands })
    }

    pub fn with_backend(backend: impl ClipboardBackend) -> Self {
        let (commands, receiver) = mpsc::channel();
        thread::spawn(move || run(backend, receiver));
        Self { commands }
    }

    /// Copie le code ; il sera effacé après `clear_after` s'il est toujours là
    /// (`None` : jamais). Renvoie `false` si la copie a échoué.
    pub fn copy(&self, code: &str, clear_after: Option<Duration>) -> bool {
        let (done, result) = mpsc::channel();
        self.commands
            .send(Command::Copy {
                code: code.to_owned(),
                clear_after,
                done,
            })
            .is_ok()
            && result.recv().unwrap_or(false)
    }

    /// Efface tout de suite les codes encore présents (à la fermeture).
    pub fn clear_now(&self) {
        let (done, result) = mpsc::channel();
        if self.commands.send(Command::ClearNow { done }).is_ok() {
            let _ = result.recv_timeout(Duration::from_secs(2));
        }
    }
}

fn run(mut backend: impl ClipboardBackend, commands: mpsc::Receiver<Command>) {
    // Codes à effacer, avec leur échéance.
    let mut pending: Vec<(String, Instant)> = Vec::new();

    let clear_if_still = |backend: &mut dyn ClipboardBackend, code: &str| {
        // Ne touche pas au presse-papiers si l'utilisateur a copié autre chose depuis.
        if backend.read().as_deref() == Some(code) {
            backend.clear();
        }
    };

    loop {
        let next_deadline = pending.iter().map(|(_, at)| *at).min();
        let command = match next_deadline {
            Some(at) => commands.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };

        match command {
            Ok(Command::Copy {
                code,
                clear_after,
                done,
            }) => {
                let ok = backend.write(&code);
                pending.retain(|(c, _)| *c != code);
                if ok && let Some(delay) = clear_after {
                    pending.push((code, Instant::now() + delay));
                }
                let _ = done.send(ok);
            }
            Ok(Command::ClearNow { done }) => {
                for (code, _) in pending.drain(..) {
                    clear_if_still(&mut backend, &code);
                }
                let _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                for (code, _) in pending.drain(..) {
                    clear_if_still(&mut backend, &code);
                }
                return;
            }
        }

        let now = Instant::now();
        let (due, rest): (Vec<_>, Vec<_>) = pending.drain(..).partition(|(_, at)| *at <= now);
        pending = rest;
        for (code, _) in due {
            clear_if_still(&mut backend, &code);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Clone)]
    struct Fake(Arc<Mutex<String>>);

    impl ClipboardBackend for Fake {
        fn read(&mut self) -> Option<String> {
            Some(self.0.lock().unwrap().clone())
        }
        fn write(&mut self, text: &str) -> bool {
            *self.0.lock().unwrap() = text.to_owned();
            true
        }
        fn clear(&mut self) -> bool {
            self.0.lock().unwrap().clear();
            true
        }
    }

    fn setup() -> (TemporaryClipboard, Arc<Mutex<String>>) {
        let value = Arc::new(Mutex::new("avant".to_owned()));
        (TemporaryClipboard::with_backend(Fake(value.clone())), value)
    }

    const SHORT: Duration = Duration::from_millis(80);

    #[test]
    fn copie_puis_efface() {
        let (clipboard, value) = setup();
        assert!(clipboard.copy("482913", Some(SHORT)));
        assert_eq!(*value.lock().unwrap(), "482913");
        thread::sleep(SHORT * 3);
        assert_eq!(*value.lock().unwrap(), "");
    }

    #[test]
    fn n_efface_pas_si_le_contenu_a_change() {
        let (clipboard, value) = setup();
        clipboard.copy("482913", Some(SHORT));
        *value.lock().unwrap() = "autre chose".into();
        thread::sleep(SHORT * 3);
        assert_eq!(*value.lock().unwrap(), "autre chose");
    }

    #[test]
    fn un_nouveau_code_n_est_pas_efface_par_l_ancien_delai() {
        let (clipboard, value) = setup();
        clipboard.copy("111111", Some(SHORT));
        clipboard.copy("222222", Some(SHORT * 5));
        thread::sleep(SHORT * 2);
        assert_eq!(*value.lock().unwrap(), "222222");
        thread::sleep(SHORT * 5);
        assert_eq!(*value.lock().unwrap(), "");
    }

    #[test]
    fn efface_a_la_fermeture() {
        let (clipboard, value) = setup();
        clipboard.copy("482913", Some(Duration::from_secs(60)));
        clipboard.clear_now();
        assert_eq!(*value.lock().unwrap(), "");
    }

    #[test]
    fn jamais_efface_sans_delai() {
        let (clipboard, value) = setup();
        clipboard.copy("482913", None);
        thread::sleep(SHORT * 2);
        assert_eq!(*value.lock().unwrap(), "482913");
    }
}
