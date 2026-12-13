import { ImapFlow, type FetchMessageObject } from 'imapflow';
import { RECENT_WINDOW_MS, type MailHandler, type MailSource } from './MailSource.js';

const HOST = 'imap.gmail.com';
const PORT = 993;
const MAILBOX = 'INBOX';
/** Un mail de code pèse quelques dizaines de Ko : on ignore les mails énormes. */
const MAX_SIZE = 5 * 1024 * 1024;

/** Position de lecture d'une boîte, pour ne jamais traiter deux fois le même mail. */
export interface MailboxCursor {
  uidValidity: string;
  lastUid: number;
}

export interface GmailImapOptions {
  /** Position connue d'une session précédente. */
  cursor?: MailboxCursor | undefined;
  /** Appelé quand la position avance (pour la sauvegarder). */
  onCursor?: ((cursor: MailboxCursor) => void) | undefined;
  now?: () => number;
  /** Fabrique de client, remplaçable dans les tests. */
  createClient?: (options: ConstructorParameters<typeof ImapFlow>[0]) => ImapFlow;
}

/**
 * Gmail en IMAP (imap.gmail.com:993, TLS), une connexion IDLE sur INBOX.
 *
 * La boîte est ouverte en lecture seule (EXAMINE) et les mails sont lus avec
 * BODY.PEEK : rien n'est jamais marqué comme lu, déplacé ou supprimé.
 */
export class GmailImap implements MailSource {
  readonly account: string;
  readonly #password: string;
  readonly #options: GmailImapOptions;
  readonly #now: () => number;
  #client: ImapFlow | null = null;
  #cursor: MailboxCursor | null;
  /** Chaîne des traitements : un seul fetch à la fois. */
  #queue: Promise<void> = Promise.resolve();

  constructor(account: string, password: string, options: GmailImapOptions = {}) {
    this.account = account;
    this.#password = password;
    this.#options = options;
    this.#now = options.now ?? Date.now;
    this.#cursor = options.cursor ?? null;
  }

  /** Teste les identifiants : connexion, authentification, déconnexion. */
  static async verify(account: string, password: string): Promise<void> {
    const client = new ImapFlow({ ...connectionOptions(account, password), verifyOnly: true });
    client.on('error', () => {});
    await client.connect();
  }

  async watch(onMail: MailHandler, onReady?: () => void): Promise<void> {
    const create = this.#options.createClient ?? ((o) => new ImapFlow(o));
    const client = create({
      ...connectionOptions(this.account, this.#password),
      // Relance l'IDLE régulièrement : une connexion morte (veille, Wi-Fi) est détectée vite.
      maxIdleTime: 4 * 60 * 1000,
      socketTimeout: 6 * 60 * 1000,
    });
    this.#client = client;

    const closed = new Promise<void>((resolve) => client.once('close', () => resolve()));
    // Sans écouteur, une erreur de socket ferait planter le processus.
    client.on('error', () => {});

    try {
      await client.connect();
      const mailbox = await client.mailboxOpen(MAILBOX, { readOnly: true });
      const uidValidity = mailbox.uidValidity.toString();
      if (this.#cursor?.uidValidity !== uidValidity) {
        // Première connexion ou boîte réindexée : les anciens UID ne valent plus rien.
        this.#cursor = { uidValidity, lastUid: 0 };
      }

      client.on('exists', () => {
        this.#enqueue(() => this.#fetchNew(client, onMail));
      });
      this.#enqueue(() => this.#fetchNew(client, onMail));
      onReady?.();
    } catch (error) {
      client.close();
      this.#client = null;
      throw error;
    }

    await closed;
    await this.#queue;
    this.#client = null;
  }

  disconnect(): void {
    this.#client?.close();
  }

  #enqueue(task: () => Promise<void>): void {
    this.#queue = this.#queue.then(task).catch(() => {
      // Une erreur de fetch ferme la connexion : watch() se termine et la reconnexion prend le relais.
      this.#client?.close();
    });
  }

  /**
   * Cherche les mails arrivés depuis la dernière position connue, ne garde que
   * ceux de moins de 5 minutes, puis télécharge leur source (en mémoire).
   */
  async #fetchNew(client: ImapFlow, onMail: MailHandler): Promise<void> {
    if (!client.usable || !this.#cursor) return;
    const cursor = this.#cursor;
    const since = this.#now() - RECENT_WINDOW_MS;

    let uids: number[];
    if (cursor.lastUid === 0) {
      // Pas de position : on cherche les mails du jour (SEARCH SINCE n'a que la date).
      const found = await client.search({ since: new Date(since) }, { uid: true });
      uids = found || [];
    } else {
      const headers = await client.fetchAll(`${cursor.lastUid + 1}:*`, { uid: true }, { uid: true });
      uids = headers.map((m) => m.uid);
    }
    uids = uids.filter((uid) => uid > cursor.lastUid);
    if (uids.length === 0) {
      await this.#advanceToEnd(client);
      return;
    }

    const metas = await client.fetchAll(uids, { uid: true, internalDate: true, size: true }, { uid: true });
    const wanted = metas
      .filter((m) => receivedAt(m) >= since && (m.size ?? 0) <= MAX_SIZE)
      .map((m) => m.uid);
    const messages = wanted.length
      ? await client.fetchAll(wanted, { uid: true, internalDate: true, source: true }, { uid: true })
      : [];

    const highest = Math.max(...uids);
    this.#setCursor({ uidValidity: cursor.uidValidity, lastUid: Math.max(cursor.lastUid, highest) });

    for (const message of messages.sort((a, b) => a.uid - b.uid)) {
      if (!message.source) continue;
      await onMail({
        account: this.account,
        id: `${cursor.uidValidity}:${message.uid}`,
        receivedAt: new Date(receivedAt(message)),
        source: message.source,
      }).catch(() => {});
    }
  }

  /** Sans mail récent, la position avance quand même jusqu'au dernier UID. */
  async #advanceToEnd(client: ImapFlow): Promise<void> {
    const cursor = this.#cursor;
    const uidNext = client.mailbox ? client.mailbox.uidNext : 0;
    if (cursor && uidNext > 1 && uidNext - 1 > cursor.lastUid) {
      this.#setCursor({ uidValidity: cursor.uidValidity, lastUid: uidNext - 1 });
    }
  }

  #setCursor(cursor: MailboxCursor): void {
    this.#cursor = cursor;
    this.#options.onCursor?.(cursor);
  }
}

function connectionOptions(account: string, password: string): ConstructorParameters<typeof ImapFlow>[0] {
  return {
    host: HOST,
    port: PORT,
    secure: true,
    auth: { user: account, pass: password },
    // Le journal d'imapflow pourrait contenir des fragments de mails : coupé.
    logger: false,
    emitLogs: false,
    disableCompression: false,
  };
}

function receivedAt(message: FetchMessageObject): number {
  const date = message.internalDate;
  if (date instanceof Date) return date.getTime();
  if (typeof date === 'string') return new Date(date).getTime();
  return 0;
}
