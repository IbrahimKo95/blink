//! Gmail en IMAP (imap.gmail.com:993, TLS), une connexion IDLE sur INBOX.
//!
//! La boîte est ouverte en lecture seule (EXAMINE) et les mails sont lus avec
//! BODY.PEEK : rien n'est jamais marqué comme lu, déplacé ou supprimé.

use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_imap::extensions::idle::IdleResponse;
use async_imap::types::Fetch;
use async_imap::{Client, Session};
use futures::TryStreamExt;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

use super::{IncomingMail, MailSource, RECENT_WINDOW, SourceEvents};
use crate::error::{Error, Result, describe_io};
use crate::state::MailboxCursor;

const HOST: &str = "imap.gmail.com";
const PORT: u16 = 993;
const MAILBOX: &str = "INBOX";
/// Un mail de code pèse quelques dizaines de Ko : on ignore les mails énormes.
const MAX_SIZE: u32 = 5 * 1024 * 1024;
/// Délai maximal d'une commande ou de la connexion.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
/// Relance l'IDLE régulièrement : une connexion morte (veille, Wi-Fi) est détectée vite.
const IDLE_RENEW: Duration = Duration::from_secs(4 * 60);

type ImapSession = Session<TlsStream<TcpStream>>;

pub struct GmailImap {
    account: String,
    password: String,
    cursor: Option<MailboxCursor>,
    now: fn() -> SystemTime,
}

impl GmailImap {
    pub fn new(
        account: impl Into<String>,
        password: impl Into<String>,
        cursor: Option<MailboxCursor>,
    ) -> Self {
        Self {
            account: account.into(),
            password: password.into(),
            cursor,
            now: SystemTime::now,
        }
    }

    /// Teste les identifiants : connexion, authentification, déconnexion.
    pub async fn verify(account: &str, password: &str) -> Result<()> {
        let mut session = connect(account, password).await?;
        let _ = timeout(COMMAND_TIMEOUT, session.logout()).await;
        Ok(())
    }

    /// Cherche les mails arrivés depuis la dernière position connue, ne garde
    /// que ceux de moins de 5 minutes, puis télécharge leur source (en mémoire).
    async fn fetch_new(
        &mut self,
        session: &mut ImapSession,
        uid_next: u32,
        events: &SourceEvents,
    ) -> Result<()> {
        let Some(cursor) = self.cursor else {
            return Ok(());
        };
        let since = (self.now)() - RECENT_WINDOW;

        let mut uids: Vec<u32> = if cursor.last_uid == 0 {
            // Pas de position : mails du jour (SEARCH SINCE n'a que la date).
            let query = format!("SINCE {}", imap_date(since));
            command(session.uid_search(query))
                .await?
                .into_iter()
                .collect()
        } else {
            let range = format!("{}:*", cursor.last_uid + 1);
            let fetches = collect(command(session.uid_fetch(range, "UID")).await?).await?;
            fetches.iter().filter_map(|f| f.uid).collect()
        };
        uids.retain(|&uid| uid > cursor.last_uid);
        uids.sort_unstable();

        let Some(&highest) = uids.last() else {
            // Rien de nouveau : la position avance quand même jusqu'au dernier UID.
            if uid_next > 1 && uid_next - 1 > cursor.last_uid {
                self.set_cursor(
                    MailboxCursor {
                        last_uid: uid_next - 1,
                        ..cursor
                    },
                    events,
                );
            }
            return Ok(());
        };

        let since_secs = since
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let metas = collect(
            command(session.uid_fetch(uid_set(&uids), "(UID INTERNALDATE RFC822.SIZE)")).await?,
        )
        .await?;
        let mut wanted: Vec<u32> = metas
            .iter()
            .filter(|f| {
                f.internal_date()
                    .is_some_and(|d| d.timestamp() >= since_secs)
                    && f.size.unwrap_or(0) <= MAX_SIZE
            })
            .filter_map(|f| f.uid)
            .collect();
        wanted.sort_unstable();

        let messages = if wanted.is_empty() {
            Vec::new()
        } else {
            collect(command(session.uid_fetch(uid_set(&wanted), "(UID BODY.PEEK[])")).await?)
                .await?
        };

        self.set_cursor(
            MailboxCursor {
                last_uid: cursor.last_uid.max(highest),
                ..cursor
            },
            events,
        );

        let mut messages: Vec<&Fetch> = messages.iter().collect();
        messages.sort_by_key(|f| f.uid);
        for message in messages {
            if let (Some(uid), Some(body)) = (message.uid, message.body()) {
                let _ = events.mails.send(IncomingMail {
                    account: self.account.clone(),
                    id: format!("{}:{uid}", cursor.uid_validity),
                    source: body.to_vec(),
                });
            }
        }
        Ok(())
    }

    fn set_cursor(&mut self, cursor: MailboxCursor, events: &SourceEvents) {
        self.cursor = Some(cursor);
        (events.on_cursor)(cursor);
    }
}

impl MailSource for GmailImap {
    fn account(&self) -> &str {
        &self.account
    }

    async fn watch(&mut self, events: &SourceEvents) -> Result<()> {
        let stop = events.stop.clone();
        // Un arrêt demandé pendant la connexion l'interrompt aussi.
        let mut session = tokio::select! {
            session = connect(&self.account, &self.password) => session?,
            () = stop.notified() => return Ok(()),
        };

        let mailbox = command(session.examine(MAILBOX)).await?;
        let uid_validity = mailbox.uid_validity.unwrap_or(0);
        let uid_next = mailbox.uid_next.unwrap_or(0);
        if self.cursor.is_none_or(|c| c.uid_validity != uid_validity) {
            // Première connexion ou boîte réindexée : les anciens UID ne valent plus rien.
            self.cursor = Some(MailboxCursor {
                uid_validity,
                last_uid: 0,
            });
        }

        self.fetch_new(&mut session, uid_next, events).await?;
        (events.on_ready)();

        loop {
            drain_unsolicited(&session);
            let mut idle = session.idle();
            command(idle.init()).await?;
            {
                let (wait, _interrupt) = idle.wait_with_timeout(IDLE_RENEW);
                // Nouveau mail ou délai écoulé : dans les deux cas, on regarde la boîte.
                tokio::select! {
                    response = wait => { let _: IdleResponse = response.map_err(imap_error)?; }
                    // Connexion abandonnée : la fermer suffit (pas de DONE ni LOGOUT).
                    () = stop.notified() => return Ok(()),
                }
            }
            // DONE : échoue vite si la connexion est morte (sortie de veille).
            session = command(idle.done()).await?;
            // UIDNEXT n'est connu qu'à l'ouverture : la position avance via les mails eux-mêmes.
            self.fetch_new(&mut session, 0, events).await?;
        }
    }
}

async fn connect(account: &str, password: &str) -> Result<ImapSession> {
    let tcp = timeout(COMMAND_TIMEOUT, TcpStream::connect((HOST, PORT)))
        .await
        .map_err(|_| Error::Connection("délai dépassé".into()))?
        .map_err(|e| Error::Connection(describe_io(&e)))?;
    let _ = tcp.set_nodelay(true);

    let server = ServerName::try_from(HOST).expect("nom de serveur valide");
    let tls = timeout(
        COMMAND_TIMEOUT,
        TlsConnector::from(TLS.clone()).connect(server, tcp),
    )
    .await
    .map_err(|_| Error::Connection("délai dépassé".into()))?
    .map_err(|e| Error::Connection(format!("TLS : {}", describe_io(&e))))?;

    let mut client = Client::new(tls);
    let greeting = command(client.read_response()).await?;
    if greeting.is_none() {
        return Err(Error::Connection("connexion coupée".into()));
    }

    match timeout(COMMAND_TIMEOUT, client.login(account, password)).await {
        Err(_) => Err(Error::Connection("délai dépassé".into())),
        Ok(Err((async_imap::error::Error::No(_), _))) => Err(Error::AuthenticationFailed),
        Ok(Err((error, _))) => Err(imap_error(error)),
        Ok(Ok(session)) => Ok(session),
    }
}

/// TLS avec les autorités de certification de Mozilla, embarquées (aucune
/// dépendance à OpenSSL ni au magasin du système).
static TLS: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
    let roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    // ring : se compile partout sans CMake ni NASM ; TLS 1.3 vers Gmail.
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    Arc::new(
        ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("versions TLS")
            .with_root_certificates(roots)
            .with_no_client_auth(),
    )
});

/// Exécute une commande IMAP avec un délai maximal.
async fn command<T, E: Into<ImapFailure>>(
    future: impl Future<Output = std::result::Result<T, E>>,
) -> Result<T> {
    match timeout(COMMAND_TIMEOUT, future).await {
        Err(_) => Err(Error::Connection("délai dépassé".into())),
        Ok(Err(error)) => Err(error.into().0),
        Ok(Ok(value)) => Ok(value),
    }
}

/// Adaptateur pour `command` : erreurs d'async-imap en erreurs Blink.
struct ImapFailure(Error);

impl From<async_imap::error::Error> for ImapFailure {
    fn from(error: async_imap::error::Error) -> Self {
        ImapFailure(imap_error(error))
    }
}

impl From<std::io::Error> for ImapFailure {
    fn from(error: std::io::Error) -> Self {
        ImapFailure(Error::Connection(describe_io(&error)))
    }
}

async fn collect(
    stream: impl futures::Stream<Item = async_imap::error::Result<Fetch>> + Unpin,
) -> Result<Vec<Fetch>> {
    command(stream.try_collect::<Vec<_>>()).await
}

/// Résumé d'une erreur IMAP sans le texte du serveur.
fn imap_error(error: async_imap::error::Error) -> Error {
    use async_imap::error::Error as E;
    match error {
        E::Io(e) => Error::Connection(describe_io(&e)),
        E::ConnectionLost => Error::Connection("connexion coupée".into()),
        E::No(_) => Error::Connection("commande refusée".into()),
        E::Bad(_) => Error::Connection("commande invalide".into()),
        _ => Error::Connection("réponse inattendue du serveur".into()),
    }
}

/// Vide les réponses spontanées du serveur (sinon leur file finit pleine).
fn drain_unsolicited(session: &ImapSession) {
    while session.unsolicited_responses.try_recv().is_ok() {}
}

fn uid_set(uids: &[u32]) -> String {
    uids.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Date IMAP (`13-Dec-2026`), en UTC.
fn imap_date(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    chrono::DateTime::from_timestamp(secs, 0)
        .unwrap_or_default()
        .format("%d-%b-%Y")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_imap() {
        let time = UNIX_EPOCH + Duration::from_secs(1_797_192_000); // 13/12/2026 20:00 UTC
        assert_eq!(imap_date(time), "13-Dec-2026");
    }

    #[test]
    fn ensemble_d_uid() {
        assert_eq!(uid_set(&[3, 4, 10]), "3,4,10");
    }
}
