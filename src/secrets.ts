import { Entry } from '@napi-rs/keyring';

/**
 * Mots de passe d'application, rangés uniquement dans le trousseau du système :
 * Gestionnaire d'identification sur Windows, Secret Service (gnome-keyring,
 * KeePassXC…) sur Linux. Jamais dans un fichier, jamais dans les logs.
 */
export interface SecretStore {
  get(email: string): string | null;
  set(email: string, password: string): void;
  /** true si un secret a été supprimé. */
  delete(email: string): boolean;
}

const SERVICE = 'blink';

export const keyringStore: SecretStore = {
  get: (email) => new Entry(SERVICE, email).getPassword(),
  set: (email, password) => new Entry(SERVICE, email).setPassword(password),
  delete: (email) => new Entry(SERVICE, email).deletePassword(),
};

/** Les mots de passe d'application Google s'affichent par blocs : « abcd efgh ijkl mnop ». */
export function normalizeAppPassword(password: string): string {
  return password.replace(/\s+/g, '');
}
