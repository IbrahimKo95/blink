use std::fmt;

/// Erreurs de Blink. Les messages sont écrits pour l'utilisateur et ne citent
/// jamais un secret ni un contenu de mail.
#[derive(Debug)]
pub enum Error {
    /// Configuration absente, illisible ou invalide.
    Config(String),
    /// Trousseau du système indisponible ou verrouillé.
    Keyring(String),
    /// Le serveur refuse les identifiants.
    AuthenticationFailed,
    /// Réseau, TLS, protocole.
    Connection(String),
    Io(std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(message) => write!(f, "{message}"),
            Error::Keyring(message) => write!(f, "trousseau : {message}"),
            Error::AuthenticationFailed => write!(f, "authentification refusée"),
            Error::Connection(message) => write!(f, "{message}"),
            Error::Io(error) => write!(f, "{}", describe_io(error)),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}

/// Nature d'une erreur d'entrée-sortie, sans son message brut.
pub fn describe_io(error: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match error.kind() {
        NotFound => "introuvable".into(),
        PermissionDenied => "accès refusé".into(),
        ConnectionRefused => "connexion refusée".into(),
        ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof => {
            "connexion coupée".into()
        }
        TimedOut => "délai dépassé".into(),
        NotConnected | NetworkUnreachable | HostUnreachable | NetworkDown => {
            "réseau indisponible".into()
        }
        other => format!("{other:?}"),
    }
}
