/**
 * Interface commune aux fournisseurs de mail (Gmail en IMAP maintenant,
 * Outlook via Microsoft Graph en V3). La détection et la sortie ne
 * connaissent que cette interface.
 */
export interface IncomingMail {
  /** Compte destinataire. */
  account: string;
  /** Identifiant stable et unique pour ce compte (anti-doublon). */
  id: string;
  receivedAt: Date;
  /** Source RFC 822, gardée en mémoire uniquement. */
  source: Buffer;
}

export type MailHandler = (mail: IncomingMail) => Promise<void>;

export interface MailSource {
  readonly account: string;
  /**
   * Se connecte, traite les mails reçus depuis moins de `recentWindowMs`, puis
   * surveille les nouveaux mails. La promesse se résout quand la connexion se
   * ferme (coupure réseau, veille, `disconnect()`) et se rejette si la
   * connexion échoue. `onReady` est appelé une fois la boîte ouverte.
   */
  watch(onMail: MailHandler, onReady?: () => void): Promise<void>;
  /** Ferme la connexion en cours ; `watch` se termine. */
  disconnect(): void;
}

/** Au démarrage et à la reconnexion, seuls les mails récents sont traités. */
export const RECENT_WINDOW_MS = 5 * 60 * 1000;
