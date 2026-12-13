import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { configDir, writeJsonAtomic } from './config.js';
import type { MailboxCursor } from './sources/GmailImap.js';

/**
 * Dernier UID traité par compte, pour ne jamais retraiter un mail après un
 * redémarrage. Ne contient que des numéros : aucun contenu de mail.
 */
export type State = Record<string, MailboxCursor>;

export function statePath(): string {
  return join(configDir(), 'state.json');
}

export function loadState(): State {
  try {
    const data: unknown = JSON.parse(readFileSync(statePath(), 'utf8'));
    if (typeof data !== 'object' || data === null) return {};
    const state: State = {};
    for (const [email, cursor] of Object.entries(data)) {
      if (
        typeof cursor === 'object' &&
        cursor !== null &&
        typeof (cursor as MailboxCursor).uidValidity === 'string' &&
        Number.isInteger((cursor as MailboxCursor).lastUid)
      ) {
        state[email] = { uidValidity: (cursor as MailboxCursor).uidValidity, lastUid: (cursor as MailboxCursor).lastUid };
      }
    }
    return state;
  } catch {
    // Fichier absent ou abîmé : on repart de zéro (fenêtre de 5 minutes).
    return {};
  }
}

/** Sauvegarde la position d'un compte (relit le fichier pour ne pas écraser les autres). */
export function saveCursor(email: string, cursor: MailboxCursor): void {
  writeJsonAtomic(statePath(), { ...loadState(), [email]: cursor });
}

export function forgetCursor(email: string): void {
  const state = loadState();
  if (!(email in state)) return;
  delete state[email];
  writeJsonAtomic(statePath(), state);
}
