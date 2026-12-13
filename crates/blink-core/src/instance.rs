//! Une seule instance de Blink à la fois (application ou `blink start`) :
//! verrou exclusif sur un fichier du dossier de configuration, libéré par le
//! système à la fin du processus, même en cas de plantage.

use std::fs::{self, File, OpenOptions, TryLockError};

use crate::config::config_dir;
use crate::error::Result;

/// Verrou tenu tant que la valeur existe.
pub struct InstanceLock {
    _file: File,
}

/// `None` si une autre instance tourne déjà.
pub fn acquire() -> Result<Option<InstanceLock>> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("blink.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(InstanceLock { _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}
