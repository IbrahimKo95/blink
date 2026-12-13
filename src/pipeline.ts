import { detectInMessage, parseMessage } from './detect/message.js';
import { log } from './log.js';
import type { IncomingMail, MailHandler } from './sources/MailSource.js';

/** Ce qui est fait d'un code détecté (copie, notification). */
export interface DetectedCode {
  code: string;
  /** Expéditeur affiché dans la notification. */
  from: string;
  /** Compte destinataire. */
  account: string;
}

export type CodeSink = (detected: DetectedCode) => Promise<void>;

/** Nombre d'identifiants gardés en mémoire pour l'anti-doublon. */
const SEEN_LIMIT = 1000;

/**
 * Transforme un mail reçu en code : lecture en mémoire, détection, puis sortie.
 * Indépendant du fournisseur. Un même mail n'est jamais traité deux fois.
 */
export function createMailHandler(sink: CodeSink): MailHandler {
  const seen = new Set<string>();

  return async (mail: IncomingMail) => {
    const key = `${mail.account}|${mail.id}`;
    if (seen.has(key)) return;
    seen.add(key);
    if (seen.size > SEEN_LIMIT) {
      const oldest = seen.values().next().value;
      if (oldest !== undefined) seen.delete(oldest);
    }

    let detected: DetectedCode | null;
    try {
      const message = await parseMessage(mail.source);
      const match = detectInMessage(message);
      detected = match ? { code: match.code, from: message.from, account: mail.account } : null;
    } catch {
      log.warn(`${mail.account} : mail illisible, ignoré`);
      return;
    }

    if (!detected) return;
    log.info(`${mail.account} : code détecté`);
    try {
      await sink(detected);
    } catch {
      log.error(`${mail.account} : impossible de livrer le code`);
    }
  };
}
