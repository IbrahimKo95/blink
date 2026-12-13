import type { Config } from '../config.js';
import { log } from '../log.js';
import type { CodeSink } from '../pipeline.js';
import type { TemporaryClipboard } from './clipboard.js';
import type { Notify } from './notify.js';

/**
 * Copie le code (sauf `autoCopy: false`) puis affiche la notification.
 * Ne dépend pas du fournisseur de mail.
 */
export function createDelivery(
  config: Pick<Config, 'autoCopy' | 'clearAfterSeconds'>,
  clipboard: TemporaryClipboard,
  notify: Notify,
): CodeSink {
  return async ({ code, from, account }) => {
    let copied = false;
    if (config.autoCopy) {
      try {
        await clipboard.copy(code, config.clearAfterSeconds * 1000);
        copied = true;
      } catch {
        log.warn('presse-papiers indisponible : notification seule');
      }
    }
    try {
      notify({ code, from, account, copied });
    } catch {
      log.warn('notification impossible');
    }
  };
}
