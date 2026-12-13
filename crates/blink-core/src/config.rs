//! Configuration : uniquement les adresses et les options. Les mots de passe
//! sont dans le trousseau du système (voir `secrets`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub accounts: Vec<AccountConfig>,
    /// `false` : notification seule, rien n'est copié.
    #[serde(default = "default_auto_copy")]
    pub auto_copy: bool,
    /// Délai avant d'effacer le presse-papiers (s'il contient encore le code). 0 : jamais.
    #[serde(default = "default_clear_after")]
    pub clear_after_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountConfig {
    pub email: String,
}

fn default_auto_copy() -> bool {
    true
}

fn default_clear_after() -> u64 {
    60
}

impl Default for Config {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            auto_copy: default_auto_copy(),
            clear_after_seconds: default_clear_after(),
        }
    }
}

impl Config {
    pub fn has_account(&self, email: &str) -> bool {
        self.accounts.iter().any(|a| a.email == email)
    }

    /// Ajoute le compte s'il n'existe pas. Renvoie `true` s'il a été ajouté.
    pub fn add_account(&mut self, email: &str) -> bool {
        if self.has_account(email) {
            return false;
        }
        self.accounts.push(AccountConfig {
            email: email.to_owned(),
        });
        true
    }

    /// Retire le compte. Renvoie `true` s'il existait.
    pub fn remove_account(&mut self, email: &str) -> bool {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.email != email);
        self.accounts.len() != before
    }
}

/// Dossier de Blink :
/// - Windows : `%APPDATA%\blink`
/// - Linux : `$XDG_CONFIG_HOME/blink`, sinon `~/.config/blink`
///
/// La variable `BLINK_CONFIG_DIR` remplace ce choix (tests, installations portables).
pub fn config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BLINK_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join("AppData/Roaming"));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    base.join("blink")
}

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_default()
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> Result<Config> {
    let path = config_path();
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
        Err(e) => return Err(e.into()),
    };
    let mut config: Config = serde_json::from_str(&raw).map_err(|e| {
        Error::Config(format!(
            "{} invalide (ligne {}) : {}",
            path.display(),
            e.line(),
            short_json_error(&e)
        ))
    })?;
    for account in &mut config.accounts {
        account.email = normalize_email(&account.email)?;
    }
    Ok(config)
}

pub fn save_config(config: &Config) -> Result<()> {
    write_json_atomic(&config_path(), config)
}

/// Adresse en minuscules, sans espaces ; erreur si elle n'a pas la forme d'une adresse.
pub fn normalize_email(email: &str) -> Result<String> {
    let normalized = email.trim().to_lowercase();
    let valid = normalized.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !normalized.chars().any(char::is_whitespace)
            && normalized.matches('@').count() == 1
    });
    if valid {
        Ok(normalized)
    } else {
        Err(Error::Config(format!(
            "adresse invalide : {}",
            email.trim()
        )))
    }
}

/// Écrit dans un fichier temporaire puis renomme : jamais de fichier à moitié écrit.
pub fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut json = serde_json::to_string_pretty(value).map_err(|e| Error::Config(e.to_string()))?;
    json.push('\n');
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

fn short_json_error(error: &serde_json::Error) -> String {
    let text = error.to_string();
    text.split(" at line").next().unwrap_or(&text).to_owned()
}
