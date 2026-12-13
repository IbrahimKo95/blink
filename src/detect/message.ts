import { convert } from 'html-to-text';
import { simpleParser, type AddressObject } from 'mailparser';
import { extractCode, type CodeMatch } from './extractCode.js';

/**
 * Mail lu en mémoire. Rien n'est jamais écrit sur le disque.
 * Indépendant du fournisseur : construit à partir du source RFC 822.
 */
export interface MailMessage {
  subject: string;
  /** Partie texte brut, vide si le mail n'en a pas. */
  text: string;
  /** Partie HTML, ou null. */
  html: string | null;
  /** Nom (ou adresse) de l'expéditeur, pour la notification. */
  from: string;
  messageId: string | null;
  date: Date | null;
}

export async function parseMessage(source: Buffer | string): Promise<MailMessage> {
  const parsed = await simpleParser(source, {
    skipHtmlToText: true,
    skipTextToHtml: true,
    skipTextLinks: true,
    skipImageLinks: true,
  });
  return {
    subject: parsed.subject ?? '',
    text: parsed.text ?? '',
    html: typeof parsed.html === 'string' ? parsed.html : null,
    from: senderName(parsed.from),
    messageId: parsed.messageId ?? null,
    date: parsed.date ?? null,
  };
}

/**
 * Cherche un code dans le sujet et le texte brut, puis dans le HTML converti
 * en texte si le texte brut n'a rien donné.
 */
export function detectInMessage(message: Pick<MailMessage, 'subject' | 'text' | 'html'>): CodeMatch | null {
  const fromText = extractCode(message.subject, message.text);
  if (fromText) return fromText;
  if (message.html) return extractCode(message.subject, htmlToText(message.html));
  return null;
}

export function htmlToText(html: string): string {
  return convert(html, {
    wordwrap: false,
    selectors: [
      { selector: 'a', options: { ignoreHref: true } },
      { selector: 'img', format: 'skip' },
      { selector: 'style', format: 'skip' },
      { selector: 'script', format: 'skip' },
      { selector: 'h1', options: { uppercase: false } },
      { selector: 'h2', options: { uppercase: false } },
      { selector: 'h3', options: { uppercase: false } },
      { selector: 'h4', options: { uppercase: false } },
      { selector: 'h5', options: { uppercase: false } },
      { selector: 'h6', options: { uppercase: false } },
      { selector: 'th', format: 'block' },
      { selector: 'table', format: 'block' },
      { selector: 'tr', format: 'block' },
      { selector: 'td', format: 'block' },
    ],
  });
}

function senderName(from: AddressObject | undefined): string {
  const first = from?.value[0];
  if (!first) return 'expéditeur inconnu';
  return first.name?.trim() || first.address || 'expéditeur inconnu';
}
