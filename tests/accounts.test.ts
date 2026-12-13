import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { addAccount, listAccounts, removeAccount } from '../src/accounts.js';
import { ConfigError, configPath, loadConfig, validateConfig } from '../src/config.js';
import type { SecretStore } from '../src/secrets.js';

function memoryStore(): SecretStore & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    get: (email) => data.get(email) ?? null,
    set: (email, password) => void data.set(email, password),
    delete: (email) => data.delete(email),
  };
}

const ok = async (): Promise<void> => {};

let dir: string;
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'blink-test-'));
  process.env['BLINK_CONFIG_DIR'] = dir;
});
afterEach(() => {
  delete process.env['BLINK_CONFIG_DIR'];
  rmSync(dir, { recursive: true, force: true });
});

describe('configuration', () => {
  it('a des valeurs par défaut sans fichier', () => {
    expect(loadConfig()).toEqual({ accounts: [], autoCopy: true, clearAfterSeconds: 60 });
  });

  it('refuse un JSON invalide', () => {
    writeFileSync(configPath(), '{ pas du json');
    expect(() => loadConfig()).toThrow(ConfigError);
  });

  it('refuse des options mal typées', () => {
    expect(() => validateConfig({ autoCopy: 'oui' })).toThrow(ConfigError);
    expect(() => validateConfig({ clearAfterSeconds: -1 })).toThrow(ConfigError);
    expect(() => validateConfig({ accounts: [{ email: 'pas-une-adresse' }] })).toThrow(ConfigError);
  });

  it('lit autoCopy: false', () => {
    writeFileSync(configPath(), JSON.stringify({ accounts: [], autoCopy: false }));
    expect(loadConfig().autoCopy).toBe(false);
  });
});

describe('comptes', () => {
  it('ajoute un compte : adresse dans la config, secret dans le trousseau', async () => {
    const secrets = memoryStore();
    const result = await addAccount(' Alice@Example.com ', 'abcd efgh ijkl mnop', { secrets, verify: ok });

    expect(result).toBe('added');
    expect(secrets.data.get('alice@example.com')).toBe('abcdefghijklmnop');

    const file = readFileSync(configPath(), 'utf8');
    expect(JSON.parse(file)).toEqual({ accounts: [{ email: 'alice@example.com' }], autoCopy: true, clearAfterSeconds: 60 });
    expect(file).not.toContain('abcd');
  });

  it("n'enregistre rien si la connexion échoue", async () => {
    const secrets = memoryStore();
    const verify = async (): Promise<void> => {
      throw Object.assign(new Error('fail'), { authenticationFailed: true });
    };
    await expect(addAccount('alice@example.com', 'mauvais', { secrets, verify })).rejects.toThrow();
    expect(secrets.data.size).toBe(0);
    expect(loadConfig().accounts).toEqual([]);
  });

  it('met à jour le mot de passe sans dupliquer le compte', async () => {
    const secrets = memoryStore();
    await addAccount('alice@example.com', 'premier', { secrets, verify: ok });
    const result = await addAccount('alice@example.com', 'second', { secrets, verify: ok });
    expect(result).toBe('updated');
    expect(loadConfig().accounts).toHaveLength(1);
    expect(secrets.data.get('alice@example.com')).toBe('second');
  });

  it('liste les comptes et signale un secret manquant', async () => {
    const secrets = memoryStore();
    await addAccount('alice@example.com', 'x', { secrets, verify: ok });
    await addAccount('bob@example.org', 'y', { secrets, verify: ok });
    secrets.data.delete('bob@example.org');
    expect(listAccounts({ secrets })).toEqual([
      { email: 'alice@example.com', hasSecret: true },
      { email: 'bob@example.org', hasSecret: false },
    ]);
  });

  it('supprime le compte et son secret', async () => {
    const secrets = memoryStore();
    await addAccount('alice@example.com', 'x', { secrets, verify: ok });
    expect(removeAccount('ALICE@example.com', { secrets })).toEqual({ removedFromConfig: true, removedSecret: true });
    expect(loadConfig().accounts).toEqual([]);
    expect(secrets.data.size).toBe(0);
    expect(removeAccount('alice@example.com', { secrets })).toEqual({ removedFromConfig: false, removedSecret: false });
  });

  it('refuse un mot de passe vide', async () => {
    await expect(addAccount('alice@example.com', '   ', { secrets: memoryStore(), verify: ok })).rejects.toThrow(
      'Mot de passe vide.',
    );
  });
});
