//! Journal minimal sur la sortie d'erreur.
//!
//! Règle : aucun code, sujet, contenu de mail ou secret. Les messages sont
//! écrits par Blink lui-même.

use std::sync::atomic::{AtomicBool, Ordering};

static QUIET: AtomicBool = AtomicBool::new(false);

/// Coupe les messages d'information (tests, application sans console).
pub fn set_quiet(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

fn write(prefix: &str, message: &str) {
    let time = chrono::Local::now().format("%H:%M:%S");
    eprintln!("[{time}] {prefix}{message}");
}

pub fn info(message: impl AsRef<str>) {
    if !QUIET.load(Ordering::Relaxed) {
        write("", message.as_ref());
    }
}

pub fn warn(message: impl AsRef<str>) {
    if !QUIET.load(Ordering::Relaxed) {
        write("attention : ", message.as_ref());
    }
}

pub fn error(message: impl AsRef<str>) {
    write("erreur : ", message.as_ref());
}

/// Heure locale formatée (`%H:%M`…) pour un instant en secondes depuis 1970.
pub fn local_time(secs: i64, format: &str) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(secs, 0)
        .single()
        .map(|t| t.format(format).to_string())
        .unwrap_or_default()
}
