//! Blink : copie dans le presse-papiers les codes de vérification reçus par mail.
//!
//! Bibliothèque sans interface, partagée par la ligne de commande et l'application.

pub mod config;
pub mod detect;
pub mod engine;
pub mod error;
pub mod icon;
pub mod instance;
pub mod log;
pub mod output;
pub mod secrets;
pub mod sources;
pub mod state;

pub use error::{Error, Result};
