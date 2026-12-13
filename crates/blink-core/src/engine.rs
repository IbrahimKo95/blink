//! Moteur de Blink, partagé par la ligne de commande et l'application :
//! - un superviseur par compte (la panne de l'un n'arrête pas les autres),
//!   reconnexion avec délai croissant, reprise après une mise en veille ;
//! - pause et reprise ;
//! - traitement des mails (anti-doublon, détection, copie, notification) ;
//! - état observable (comptes, pause, derniers codes) pour l'icône.

use std::collections::{HashSet, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::detect::{detect_in_message, parse_message};
use crate::error::Error;
use crate::log;
use crate::output::{self, DetectedCode, TemporaryClipboard};
use crate::secrets::SecretStore;
use crate::sources::gmail_imap::GmailImap;
use crate::sources::{IncomingMail, MailSource, SourceEvents};
use crate::state::{MailboxCursor, load_state, save_cursor};

const MIN_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(5 * 60);
/// En dessous de cette durée, une connexion qui tombe compte comme un échec.
const STABLE_AFTER: Duration = Duration::from_secs(60);
/// Nombre de codes gardés en mémoire.
const HISTORY_SIZE: usize = 10;
/// Nombre d'identifiants de mails gardés pour l'anti-doublon.
const SEEN_SIZE: usize = 1000;
/// Détection de veille : un minuteur de 10 s qui se réveille 20 s trop tard.
const WAKE_INTERVAL: Duration = Duration::from_secs(10);
const WAKE_TOLERANCE: Duration = Duration::from_secs(20);

/// État d'un compte, pour l'icône et le menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountState {
    Connecting,
    Connected,
    /// Nouvelle tentative à l'instant indiqué.
    Retrying {
        at: SystemTime,
        reason: String,
    },
    /// Problème que Blink ne peut pas résoudre seul (mot de passe refusé ou absent, trousseau).
    Error(String),
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStatus {
    pub email: String,
    pub state: AccountState,
}

/// Code reçu, gardé en mémoire uniquement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub code: String,
    pub from: String,
    pub account: String,
    pub received_at: SystemTime,
}

/// État global, du plus récent au plus ancien pour l'historique.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub accounts: Vec<AccountStatus>,
    pub paused: bool,
    pub history: Vec<HistoryEntry>,
}

/// Résumé pour la couleur de l'icône.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overall {
    Ok,
    Reconnecting,
    Error,
    Paused,
}

impl Snapshot {
    pub fn overall(&self) -> Overall {
        if self.paused {
            return Overall::Paused;
        }
        if self
            .accounts
            .iter()
            .any(|a| matches!(a.state, AccountState::Error(_)))
        {
            return Overall::Error;
        }
        if self
            .accounts
            .iter()
            .any(|a| !matches!(a.state, AccountState::Connected))
        {
            return Overall::Reconnecting;
        }
        Overall::Ok
    }
}

struct AccountHandle {
    email: String,
    interrupt: Arc<Notify>,
    cancelled: Arc<AtomicBool>,
    task: JoinHandle<()>,
}

struct Shared {
    config: RwLock<Config>,
    snapshot: watch::Sender<Snapshot>,
    paused: watch::Sender<bool>,
    clipboard: Option<TemporaryClipboard>,
    mails: mpsc::UnboundedSender<IncomingMail>,
}

impl Shared {
    fn set_state(&self, email: &str, state: AccountState) {
        self.snapshot.send_if_modified(|snapshot| {
            match snapshot.accounts.iter_mut().find(|a| a.email == email) {
                Some(account) if account.state == state => false,
                Some(account) => {
                    account.state = state;
                    true
                }
                None => false,
            }
        });
    }
}

/// Poignée vers le moteur en marche. Doit être créée dans un runtime tokio.
pub struct Engine {
    shared: Arc<Shared>,
    secrets: Arc<dyn SecretStore>,
    accounts: Mutex<Vec<AccountHandle>>,
    wake_task: JoinHandle<()>,
}

impl Engine {
    /// Démarre la surveillance de tous les comptes de la configuration.
    pub fn start(config: Config, secrets: Arc<dyn SecretStore>) -> Arc<Self> {
        let (mails_tx, mails_rx) = mpsc::unbounded_channel();
        let clipboard = TemporaryClipboard::system();
        if clipboard.is_none() {
            log::warn("presse-papiers indisponible : notification seule");
        }
        let shared = Arc::new(Shared {
            config: RwLock::new(config.clone()),
            snapshot: watch::Sender::new(Snapshot::default()),
            paused: watch::Sender::new(false),
            clipboard,
            mails: mails_tx,
        });

        spawn_processing(shared.clone(), mails_rx);

        let engine = Arc::new_cyclic(|weak: &std::sync::Weak<Engine>| {
            let weak = weak.clone();
            let wake_task = tokio::spawn(watch_for_wake(move || {
                if let Some(engine) = weak.upgrade() {
                    log::info("sortie de veille : reconnexion");
                    engine.reconnect_now();
                }
            }));
            Engine {
                shared,
                secrets,
                accounts: Mutex::new(Vec::new()),
                wake_task,
            }
        });
        engine.start_accounts(&config);
        engine
    }

    /// État courant et ses changements.
    pub fn subscribe(&self) -> watch::Receiver<Snapshot> {
        self.shared.snapshot.subscribe()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.shared.snapshot.borrow().clone()
    }

    /// Coupe les connexions (veille, réseau) et reconnecte tout de suite.
    pub fn reconnect_now(&self) {
        for account in self.accounts.lock().expect("comptes").iter() {
            account.interrupt.notify_one();
        }
    }

    pub fn pause(&self) {
        self.shared.paused.send_replace(true);
        self.shared.snapshot.send_modify(|s| s.paused = true);
        self.reconnect_now();
        log::info("surveillance en pause");
    }

    pub fn resume(&self) {
        self.shared.paused.send_replace(false);
        self.shared.snapshot.send_modify(|s| s.paused = false);
        log::info("surveillance reprise");
    }

    /// Recopie un code de l'historique (0 : le plus récent).
    pub fn copy_again(&self, index: usize) -> bool {
        let Some(entry) = self.shared.snapshot.borrow().history.get(index).cloned() else {
            return false;
        };
        let clear_after = {
            let config = self.shared.config.read().expect("config");
            (config.clear_after_seconds > 0)
                .then(|| Duration::from_secs(config.clear_after_seconds))
        };
        self.shared
            .clipboard
            .as_ref()
            .is_some_and(|c| c.copy(&entry.code, clear_after))
    }

    /// Nouvelle configuration : options appliquées tout de suite, comptes
    /// ajoutés ou retirés démarrés ou arrêtés.
    pub fn apply_config(&self, config: Config) {
        let wanted: Vec<String> = config.accounts.iter().map(|a| a.email.clone()).collect();
        *self.shared.config.write().expect("config") = config.clone();

        let mut accounts = self.accounts.lock().expect("comptes");
        accounts.retain(|account| {
            let keep = wanted.contains(&account.email);
            if !keep {
                stop_account(account);
            }
            keep
        });
        let running: HashSet<String> = accounts.iter().map(|a| a.email.clone()).collect();
        drop(accounts);

        self.shared
            .snapshot
            .send_modify(|s| s.accounts.retain(|a| wanted.contains(&a.email)));
        let added = Config {
            accounts: config
                .accounts
                .into_iter()
                .filter(|a| !running.contains(&a.email))
                .collect(),
            ..Config::default()
        };
        self.start_accounts(&added);
    }

    /// Redémarre un compte (après un changement de mot de passe).
    pub fn restart_account(&self, email: &str) {
        let config = {
            let mut accounts = self.accounts.lock().expect("comptes");
            if let Some(position) = accounts.iter().position(|a| a.email == email) {
                stop_account(&accounts.remove(position));
            }
            self.shared
                .snapshot
                .send_modify(|s| s.accounts.retain(|a| a.email != email));
            Config {
                accounts: vec![crate::config::AccountConfig {
                    email: email.to_owned(),
                }],
                ..Config::default()
            }
        };
        self.start_accounts(&config);
    }

    /// Arrête tout et vide le presse-papiers s'il contient encore un code.
    pub fn shutdown(&self) {
        self.wake_task.abort();
        for account in self.accounts.lock().expect("comptes").drain(..) {
            stop_account(&account);
        }
        if let Some(clipboard) = &self.shared.clipboard {
            clipboard.clear_now();
        }
    }

    fn start_accounts(&self, config: &Config) {
        let state = load_state();
        let mut accounts = self.accounts.lock().expect("comptes");
        for account in &config.accounts {
            let email = account.email.clone();
            self.shared.snapshot.send_modify(|s| {
                s.accounts.push(AccountStatus {
                    email: email.clone(),
                    state: AccountState::Connecting,
                });
            });

            let password = match self.secrets.get(&email) {
                Ok(Some(password)) => password,
                Ok(None) => {
                    log::error(format!(
                        "{email} : mot de passe absent du trousseau (blink add {email})"
                    ));
                    self.shared
                        .set_state(&email, AccountState::Error("mot de passe absent".into()));
                    continue;
                }
                Err(error) => {
                    log::error(format!("{email} : {error}"));
                    self.shared
                        .set_state(&email, AccountState::Error(error.to_string()));
                    continue;
                }
            };

            let interrupt = Arc::new(Notify::new());
            let cancelled = Arc::new(AtomicBool::new(false));
            let source = GmailImap::new(&email, password, state.get(&email).copied());
            let task = tokio::spawn(supervise(
                source,
                self.shared.clone(),
                interrupt.clone(),
                cancelled.clone(),
                Box::new(|email: &str, cursor| {
                    if save_cursor(email, cursor).is_err() {
                        log::warn(format!("{email} : position non sauvegardée"));
                    }
                }),
            ));
            accounts.push(AccountHandle {
                email,
                interrupt,
                cancelled,
                task,
            });
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.wake_task.abort();
    }
}

fn stop_account(account: &AccountHandle) {
    account.cancelled.store(true, Ordering::SeqCst);
    account.interrupt.notify_one();
    account.task.abort();
}

type CursorSink = Box<dyn Fn(&str, MailboxCursor) + Send + Sync>;

/// Garde un compte connecté.
async fn supervise<S: MailSource>(
    mut source: S,
    shared: Arc<Shared>,
    interrupt: Arc<Notify>,
    cancelled: Arc<AtomicBool>,
    save: CursorSink,
) {
    let email = source.account().to_owned();
    let save = Arc::new(save);
    let mut paused = shared.paused.subscribe();
    let mut failures: u32 = 0;

    while !cancelled.load(Ordering::SeqCst) {
        if *paused.borrow_and_update() {
            shared.set_state(&email, AccountState::Paused);
            // Attend la reprise (ou l'arrêt du compte).
            tokio::select! {
                _ = paused.wait_for(|p| !p) => {}
                () = interrupt.notified() => {}
            }
            failures = 0;
            continue;
        }

        shared.set_state(&email, AccountState::Connecting);
        log::info(format!("{email} : connexion…"));
        let started = Instant::now();
        let events = {
            let ready_shared = shared.clone();
            let ready_email = email.clone();
            let cursor_email = email.clone();
            let save = save.clone();
            SourceEvents {
                mails: shared.mails.clone(),
                stop: interrupt.clone(),
                on_ready: Box::new(move || {
                    ready_shared.set_state(&ready_email, AccountState::Connected);
                    log::info(format!("{ready_email} : connecté, en attente de mails"));
                }),
                on_cursor: Box::new(move |cursor| save(&cursor_email, cursor)),
            }
        };

        let result = source.watch(&events).await;
        if cancelled.load(Ordering::SeqCst) {
            break;
        }
        if *paused.borrow() {
            continue;
        }

        let (delay, reason) = match result {
            Ok(()) => {
                failures = if started.elapsed() >= STABLE_AFTER {
                    0
                } else {
                    failures + 1
                };
                log::warn(format!("{email} : connexion perdue"));
                (delay_for(failures, jitter()), "connexion perdue".to_owned())
            }
            Err(Error::AuthenticationFailed) => {
                log::warn(format!(
                    "{email} : mot de passe refusé. S'il a été révoqué : blink add {email}"
                ));
                // Délai maximal pour ne pas faire bloquer le compte.
                shared.set_state(&email, AccountState::Error("mot de passe refusé".into()));
                (MAX_DELAY, String::new())
            }
            Err(error) => {
                failures += 1;
                log::warn(format!("{email} : échec de connexion ({error})"));
                (delay_for(failures, jitter()), error.to_string())
            }
        };

        if !reason.is_empty() {
            shared.set_state(
                &email,
                AccountState::Retrying {
                    at: SystemTime::now() + delay,
                    reason,
                },
            );
        }
        log::info(format!(
            "{email} : nouvelle tentative dans {} s",
            delay.as_secs().max(1)
        ));
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = interrupt.notified() => {}
            _ = paused.changed() => {}
        }
    }
}

/// Délai avant la tentative suivante : 1 s, 2 s, 4 s… jusqu'à 5 min, ±20 %.
/// `jitter` est entre 0 et 1.
pub fn delay_for(failures: u32, jitter: f64) -> Duration {
    if failures == 0 {
        return MIN_DELAY;
    }
    let base = MIN_DELAY.as_secs_f64() * 2f64.powi(failures.min(20) as i32 - 1);
    let base = base.min(MAX_DELAY.as_secs_f64());
    let factor = 1.0 + (jitter.clamp(0.0, 1.0) * 0.4 - 0.2);
    Duration::from_secs_f64((base * factor).min(MAX_DELAY.as_secs_f64()))
}

fn jitter() -> f64 {
    (RandomState::new().hash_one(Instant::now()) % 10_000) as f64 / 10_000.0
}

/// Détecte une sortie de veille : un minuteur régulier qui se réveille bien
/// plus tard que prévu signifie que la machine était suspendue.
async fn watch_for_wake(on_wake: impl Fn() + Send + 'static) {
    let mut last = SystemTime::now();
    loop {
        tokio::time::sleep(WAKE_INTERVAL).await;
        let now = SystemTime::now();
        if now.duration_since(last).unwrap_or_default() > WAKE_INTERVAL + WAKE_TOLERANCE {
            on_wake();
        }
        last = now;
    }
}

/// Fil de traitement des mails : lecture, détection, copie, notification.
/// Hors du runtime asynchrone pour ne jamais retarder les connexions.
fn spawn_processing(shared: Arc<Shared>, mut mails: mpsc::UnboundedReceiver<IncomingMail>) {
    thread::Builder::new()
        .name("blink-traitement".into())
        .spawn(move || {
            // Compile les expressions régulières avant le premier mail.
            let _ = crate::detect::extract_code("", "code 000000");
            let mut seen = Seen::default();
            while let Some(mail) = mails.blocking_recv() {
                if !seen.insert(format!("{}|{}", mail.account, mail.id)) {
                    continue;
                }
                let Some(detected) = detect(&mail) else {
                    continue;
                };
                log::info(format!("{} : code détecté", mail.account));

                let config = shared.config.read().expect("config").clone();
                output::deliver(
                    &detected,
                    &config,
                    shared.clipboard.as_ref(),
                    output::notify::notify,
                );

                shared.snapshot.send_modify(|s| {
                    s.history.insert(
                        0,
                        HistoryEntry {
                            code: detected.code,
                            from: detected.from,
                            account: detected.account,
                            received_at: SystemTime::now(),
                        },
                    );
                    s.history.truncate(HISTORY_SIZE);
                });
            }
        })
        .expect("fil de traitement");
}

fn detect(mail: &IncomingMail) -> Option<DetectedCode> {
    let Some(message) = parse_message(&mail.source) else {
        log::warn(format!("{} : mail illisible, ignoré", mail.account));
        return None;
    };
    let found = detect_in_message(&message)?;
    Some(DetectedCode {
        code: found.code,
        from: message.from,
        account: mail.account.clone(),
    })
}

/// Identifiants déjà traités, en nombre limité.
#[derive(Default)]
struct Seen {
    set: HashSet<String>,
    order: VecDeque<String>,
}

impl Seen {
    /// `false` si l'identifiant était déjà connu.
    fn insert(&mut self, key: String) -> bool {
        if !self.set.insert(key.clone()) {
            return false;
        }
        self.order.push_back(key);
        if self.order.len() > SEEN_SIZE
            && let Some(oldest) = self.order.pop_front()
        {
            self.set.remove(&oldest);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delais_croissants_jusqu_a_5_minutes() {
        let delays: Vec<u64> = (0..12).map(|f| delay_for(f, 0.5).as_secs()).collect();
        assert_eq!(delays, [1, 1, 2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
    }

    #[test]
    fn alea_de_20_pour_cent() {
        assert_eq!(delay_for(5, 0.0).as_millis(), 12_800);
        assert_eq!(delay_for(5, 1.0).as_millis(), 19_200);
    }

    #[test]
    fn anti_doublon_borne() {
        let mut seen = Seen::default();
        assert!(seen.insert("a".into()));
        assert!(!seen.insert("a".into()));
        for i in 0..SEEN_SIZE {
            seen.insert(i.to_string());
        }
        assert!(seen.insert("a".into()), "le plus ancien est oublié");
        assert_eq!(seen.set.len(), SEEN_SIZE);
    }

    fn status(state: AccountState) -> AccountStatus {
        AccountStatus {
            email: "a@example.com".into(),
            state,
        }
    }

    #[test]
    fn etat_de_l_icone() {
        let mut snapshot = Snapshot {
            accounts: vec![status(AccountState::Connected)],
            ..Default::default()
        };
        assert_eq!(snapshot.overall(), Overall::Ok);
        snapshot.accounts.push(status(AccountState::Retrying {
            at: SystemTime::now(),
            reason: "x".into(),
        }));
        assert_eq!(snapshot.overall(), Overall::Reconnecting);
        snapshot
            .accounts
            .push(status(AccountState::Error("mot de passe refusé".into())));
        assert_eq!(snapshot.overall(), Overall::Error);
        snapshot.paused = true;
        assert_eq!(snapshot.overall(), Overall::Paused);
    }
}
