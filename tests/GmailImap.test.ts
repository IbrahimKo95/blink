import { EventEmitter } from 'node:events';
import type { ImapFlow } from 'imapflow';
import { describe, expect, it } from 'vitest';
import { GmailImap, type MailboxCursor } from '../src/sources/GmailImap.js';
import type { IncomingMail } from '../src/sources/MailSource.js';

const NOW = Date.parse('2026-12-13T20:00:00Z');
const minutesAgo = (m: number): Date => new Date(NOW - m * 60_000);

interface FakeMessage {
  uid: number;
  internalDate: Date;
}

/** Faux client imapflow : juste ce que GmailImap utilise, et un relevé des commandes. */
class FakeClient extends EventEmitter {
  usable = true;
  mailbox: { uidValidity: bigint; uidNext: number } | false = false;
  commands: string[] = [];
  openedReadOnly: boolean | undefined;

  constructor(public messages: FakeMessage[]) {
    super();
  }

  async connect(): Promise<void> {
    this.commands.push('connect');
  }

  async mailboxOpen(path: string, options: { readOnly?: boolean }): Promise<{ uidValidity: bigint; uidNext: number }> {
    this.commands.push(`open ${path}`);
    this.openedReadOnly = options.readOnly;
    this.mailbox = { uidValidity: 7n, uidNext: this.uidNext() };
    return this.mailbox;
  }

  async search(query: { since: Date }): Promise<number[]> {
    this.commands.push('search');
    const day = new Date(query.since);
    day.setUTCHours(0, 0, 0, 0);
    return this.messages.filter((m) => m.internalDate >= day).map((m) => m.uid);
  }

  async fetchAll(range: string | number[], query: { source?: boolean }): Promise<Array<FakeMessage & { source?: Buffer; size: number }>> {
    this.commands.push(query.source ? 'fetch-source' : 'fetch');
    let selected: FakeMessage[];
    if (typeof range === 'string') {
      const from = Number(range.split(':')[0]);
      selected = this.messages.filter((m) => m.uid >= from);
      // Comme un vrai serveur, « N:* » renvoie au moins le dernier message.
      const last = this.messages.at(-1);
      if (selected.length === 0 && last) selected = [last];
    } else {
      selected = this.messages.filter((m) => range.includes(m.uid));
    }
    return selected.map((m) => ({
      ...m,
      size: 100,
      ...(query.source ? { source: Buffer.from(`Subject: test ${m.uid}\r\n\r\nCode : 4821${m.uid}`) } : {}),
    }));
  }

  close(): void {
    this.usable = false;
    this.emit('close');
  }

  deliver(message: FakeMessage): void {
    this.messages.push(message);
    if (this.mailbox) this.mailbox.uidNext = this.uidNext();
    this.emit('exists', { path: 'INBOX', count: this.messages.length, prevCount: this.messages.length - 1 });
  }

  uidNext(): number {
    return Math.max(0, ...this.messages.map((m) => m.uid)) + 1;
  }
}

async function run(
  client: FakeClient,
  cursor?: MailboxCursor,
  during?: () => Promise<void>,
): Promise<{ received: IncomingMail[]; cursors: MailboxCursor[] }> {
  const received: IncomingMail[] = [];
  const cursors: MailboxCursor[] = [];
  const source = new GmailImap('alice@example.com', 'secret', {
    cursor,
    onCursor: (c) => cursors.push(c),
    now: () => NOW,
    createClient: () => client as unknown as ImapFlow,
  });
  const done = source.watch(async (mail) => {
    received.push(mail);
  });
  await tick();
  await during?.();
  source.disconnect();
  await done;
  return { received, cursors };
}

const tick = (): Promise<void> => new Promise((r) => setTimeout(r, 10));

describe('GmailImap', () => {
  it('ouvre INBOX en lecture seule', async () => {
    const client = new FakeClient([]);
    await run(client);
    expect(client.commands).toContain('open INBOX');
    expect(client.openedReadOnly).toBe(true);
  });

  it('au démarrage, ne traite que les mails de moins de 5 minutes', async () => {
    const client = new FakeClient([
      { uid: 1, internalDate: minutesAgo(60 * 24 * 2) },
      { uid: 2, internalDate: minutesAgo(30) },
      { uid: 3, internalDate: minutesAgo(4) },
      { uid: 4, internalDate: minutesAgo(1) },
    ]);
    const { received, cursors } = await run(client);
    expect(received.map((m) => m.id)).toEqual(['7:3', '7:4']);
    expect(cursors.at(-1)).toEqual({ uidValidity: '7', lastUid: 4 });
  });

  it('traite un nouveau mail une seule fois', async () => {
    const client = new FakeClient([{ uid: 10, internalDate: minutesAgo(60) }]);
    const { received } = await run(client, undefined, async () => {
      client.deliver({ uid: 11, internalDate: minutesAgo(0) });
      await tick();
      // Événement en double sans nouveau mail : rien de plus.
      client.emit('exists', { path: 'INBOX', count: 2, prevCount: 2 });
      await tick();
    });
    expect(received.map((m) => m.id)).toEqual(['7:11']);
  });

  it('à la reconnexion, reprend après la dernière position connue', async () => {
    const client = new FakeClient([
      { uid: 20, internalDate: minutesAgo(3) },
      { uid: 21, internalDate: minutesAgo(2) },
    ]);
    const { received } = await run(client, { uidValidity: '7', lastUid: 20 });
    expect(received.map((m) => m.id)).toEqual(['7:21']);
  });

  it('ignore une position dont l’UIDVALIDITY a changé', async () => {
    const client = new FakeClient([{ uid: 2, internalDate: minutesAgo(1) }]);
    const { received } = await run(client, { uidValidity: '6', lastUid: 900 });
    expect(received.map((m) => m.id)).toEqual(['7:2']);
  });

  it('ne télécharge pas le contenu des mails anciens', async () => {
    const client = new FakeClient([{ uid: 1, internalDate: minutesAgo(10) }]);
    await run(client);
    expect(client.commands).not.toContain('fetch-source');
  });
});
