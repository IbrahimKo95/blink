import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

/**
 * Configuration de Blink. Ne contient que les adresses et les options :
 * les mots de passe sont dans le trousseau du système (voir secrets.ts).
 */
export interface Config {
  accounts: AccountConfig[];
  /** false : notification seule, rien n'est copié. */
  autoCopy: boolean;
  /** Délai avant d'effacer le presse-papiers (s'il contient encore le code). */
  clearAfterSeconds: number;
}

export interface AccountConfig {
  email: string;
}

export const DEFAULT_CONFIG: Readonly<Config> = Object.freeze({
  accounts: [],
  autoCopy: true,
  clearAfterSeconds: 60,
});

/**
 * Dossier de Blink :
 * - Windows : %APPDATA%\blink
 * - Linux : $XDG_CONFIG_HOME/blink, sinon ~/.config/blink
 * La variable BLINK_CONFIG_DIR remplace ce choix (tests, installations portables).
 */
export function configDir(): string {
  const override = process.env['BLINK_CONFIG_DIR'];
  if (override) return override;
  if (process.platform === 'win32') {
    return join(process.env['APPDATA'] ?? join(homedir(), 'AppData', 'Roaming'), 'blink');
  }
  return join(process.env['XDG_CONFIG_HOME'] ?? join(homedir(), '.config'), 'blink');
}

export function configPath(): string {
  return join(configDir(), 'config.json');
}

export function loadConfig(): Config {
  let raw: string;
  try {
    raw = readFileSync(configPath(), 'utf8');
  } catch (error) {
    if (isNotFound(error)) return { ...DEFAULT_CONFIG, accounts: [] };
    throw error;
  }
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    throw new ConfigError(`${configPath()} n'est pas un JSON valide.`);
  }
  return validateConfig(data);
}

export function saveConfig(config: Config): void {
  writeJsonAtomic(configPath(), config);
}

export function validateConfig(data: unknown): Config {
  if (!isObject(data)) throw new ConfigError('La configuration doit être un objet JSON.');

  const accounts = data['accounts'] ?? [];
  if (!Array.isArray(accounts)) throw new ConfigError('"accounts" doit être une liste.');
  const parsedAccounts = accounts.map((a: unknown, i): AccountConfig => {
    if (!isObject(a) || typeof a['email'] !== 'string') {
      throw new ConfigError(`"accounts[${i}].email" doit être une adresse.`);
    }
    return { email: normalizeEmail(a['email']) };
  });

  const autoCopy = data['autoCopy'] ?? DEFAULT_CONFIG.autoCopy;
  if (typeof autoCopy !== 'boolean') throw new ConfigError('"autoCopy" doit valoir true ou false.');

  const clearAfterSeconds = data['clearAfterSeconds'] ?? DEFAULT_CONFIG.clearAfterSeconds;
  if (typeof clearAfterSeconds !== 'number' || !Number.isFinite(clearAfterSeconds) || clearAfterSeconds < 0) {
    throw new ConfigError('"clearAfterSeconds" doit être un nombre positif (0 : ne jamais effacer).');
  }

  return { accounts: parsedAccounts, autoCopy, clearAfterSeconds };
}

export function normalizeEmail(email: string): string {
  const normalized = email.trim().toLowerCase();
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(normalized)) {
    throw new ConfigError(`Adresse invalide : ${email}`);
  }
  return normalized;
}

export function hasAccount(config: Config, email: string): boolean {
  const normalized = normalizeEmail(email);
  return config.accounts.some((a) => a.email === normalized);
}

export function withAccount(config: Config, email: string): Config {
  if (hasAccount(config, email)) return config;
  return { ...config, accounts: [...config.accounts, { email: normalizeEmail(email) }] };
}

export function withoutAccount(config: Config, email: string): Config {
  const normalized = normalizeEmail(email);
  return { ...config, accounts: config.accounts.filter((a) => a.email !== normalized) };
}

export class ConfigError extends Error {
  override name = 'ConfigError';
}

/** Écrit dans un fichier temporaire puis renomme : jamais de fichier à moitié écrit. */
export function writeJsonAtomic(path: string, data: unknown): void {
  mkdirSync(configDir(), { recursive: true, mode: 0o700 });
  const tmp = `${path}.${process.pid}.tmp`;
  writeFileSync(tmp, `${JSON.stringify(data, null, 2)}\n`, { mode: 0o600 });
  renameSync(tmp, path);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function isNotFound(error: unknown): boolean {
  return isObject(error) && error['code'] === 'ENOENT';
}
