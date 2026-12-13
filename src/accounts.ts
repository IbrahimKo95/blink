import { hasAccount, loadConfig, normalizeEmail, saveConfig, withAccount, withoutAccount } from './config.js';
import { normalizeAppPassword, type SecretStore } from './secrets.js';
import { forgetCursor } from './state.js';

export interface AccountDeps {
  secrets: SecretStore;
  /** Teste la connexion avant d'enregistrer quoi que ce soit ; lève une erreur en cas d'échec. */
  verify: (email: string, password: string) => Promise<void>;
}

export type AddResult = 'added' | 'updated';

/**
 * Ajoute un compte (ou remplace son mot de passe). Rien n'est enregistré si la
 * connexion échoue.
 */
export async function addAccount(email: string, password: string, deps: AccountDeps): Promise<AddResult> {
  const address = normalizeEmail(email);
  const secret = normalizeAppPassword(password);
  if (!secret) throw new Error('Mot de passe vide.');

  await deps.verify(address, secret);

  const config = loadConfig();
  const existed = hasAccount(config, address);
  deps.secrets.set(address, secret);
  if (!existed) saveConfig(withAccount(config, address));
  return existed ? 'updated' : 'added';
}

export interface RemoveResult {
  removedFromConfig: boolean;
  removedSecret: boolean;
}

/** Supprime le compte de la configuration et son secret du trousseau. */
export function removeAccount(email: string, deps: Pick<AccountDeps, 'secrets'>): RemoveResult {
  const address = normalizeEmail(email);
  const config = loadConfig();
  const removedFromConfig = hasAccount(config, address);
  if (removedFromConfig) saveConfig(withoutAccount(config, address));
  const removedSecret = deps.secrets.delete(address);
  forgetCursor(address);
  return { removedFromConfig, removedSecret };
}

export interface AccountStatus {
  email: string;
  hasSecret: boolean;
}

export function listAccounts(deps: Pick<AccountDeps, 'secrets'>): AccountStatus[] {
  return loadConfig().accounts.map(({ email }) => {
    let hasSecret = false;
    try {
      hasSecret = deps.secrets.get(email) !== null;
    } catch {
      hasSecret = false;
    }
    return { email, hasSecret };
  });
}
