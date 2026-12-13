/**
 * Journal minimal sur la sortie d'erreur.
 *
 * Règle : aucun code, sujet, contenu de mail ou secret. Les messages sont
 * écrits par Blink lui-même ; les erreurs externes passent par `describeError`,
 * qui ne garde que leur nature.
 */
type Level = 'info' | 'warn' | 'error';

const quiet = (): boolean => process.env['BLINK_QUIET'] === '1';

function write(level: Level, message: string): void {
  if (quiet() && level === 'info') return;
  const time = new Date().toLocaleTimeString('fr-FR', { hour12: false });
  const prefix = level === 'info' ? '' : level === 'warn' ? 'attention : ' : 'erreur : ';
  process.stderr.write(`[${time}] ${prefix}${message}\n`);
}

export const log = {
  info: (message: string): void => write('info', message),
  warn: (message: string): void => write('warn', message),
  error: (message: string): void => write('error', message),
};

/**
 * Résumé d'une erreur sans son message brut, qui pourrait citer une réponse du
 * serveur ou un fragment de mail.
 */
export function describeError(error: unknown): string {
  if (typeof error !== 'object' || error === null) return 'erreur inconnue';
  const e = error as { code?: unknown; name?: unknown; authenticationFailed?: unknown };
  if (e.authenticationFailed === true) return 'authentification refusée';
  if (typeof e.code === 'string') {
    switch (e.code) {
      case 'ENOTFOUND':
      case 'EAI_AGAIN':
        return 'serveur introuvable (pas de réseau ?)';
      case 'ECONNREFUSED':
        return 'connexion refusée';
      case 'ECONNRESET':
        return 'connexion coupée';
      case 'ETIMEDOUT':
      case 'ETIMEOUT':
      case 'NoConnection':
        return 'délai dépassé';
      default:
        return e.code;
    }
  }
  return typeof e.name === 'string' ? e.name : 'erreur inconnue';
}
