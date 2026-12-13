import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { detectInMessage, parseMessage } from '../src/detect/message.js';

/**
 * Chaque mail de tests/fixtures porte l'en-tête `X-Blink-Expected` :
 * le code attendu, ou `none` s'il ne faut rien copier.
 */
const root = join(import.meta.dirname, 'fixtures');

function load(dir: string): Array<{ name: string; source: Buffer; expected: string | null }> {
  return readdirSync(join(root, dir))
    .filter((f) => f.endsWith('.eml'))
    .sort()
    .map((name) => {
      const source = readFileSync(join(root, dir, name));
      const header = /^X-Blink-Expected: *(.+?)\s*$/m.exec(source.toString('utf8'));
      if (!header?.[1]) throw new Error(`${name} : en-tête X-Blink-Expected manquant`);
      return { name, source, expected: header[1] === 'none' ? null : header[1] };
    });
}

const withCode = load('with-code');
const withoutCode = load('without-code');

describe('mails avec code', () => {
  it('contient au moins 15 mails', () => {
    expect(withCode.length).toBeGreaterThanOrEqual(15);
  });

  it.each(withCode)('$name', async ({ source, expected }) => {
    expect(expected).not.toBeNull();
    const result = detectInMessage(await parseMessage(source));
    expect(result?.code ?? null).toBe(expected);
  });
});

describe('mails sans code', () => {
  it('contient au moins 10 mails', () => {
    expect(withoutCode.length).toBeGreaterThanOrEqual(10);
  });

  it.each(withoutCode)('$name', async ({ source, expected }) => {
    expect(expected).toBeNull();
    const result = detectInMessage(await parseMessage(source));
    expect(result).toBeNull();
  });
});
