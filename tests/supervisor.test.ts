import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MailHandler, MailSource } from '../src/sources/MailSource.js';
import { forgetCursor, loadState, saveCursor } from '../src/state.js';
import { AccountSupervisor, watchForWake } from '../src/supervisor.js';

process.env['BLINK_QUIET'] = '1';

type Outcome = 'fail' | 'auth' | { connectedFor: number };

/** Source qui joue un scénario : échec, refus d'authentification, ou connexion qui dure puis tombe. */
class ScriptedSource implements MailSource {
  readonly account: string;
  attempts = 0;
  disconnects = 0;
  #release: (() => void) | null = null;

  constructor(
    account: string,
    private outcomes: Outcome[],
    private clock: { now: number },
    private onEmpty: () => void,
  ) {
    this.account = account;
  }

  async watch(_onMail: MailHandler): Promise<void> {
    this.attempts++;
    const outcome = this.outcomes.shift();
    if (outcome === undefined) {
      return new Promise((resolve) => {
        this.#release = resolve;
        this.onEmpty();
      });
    }
    if (outcome === 'fail') throw Object.assign(new Error('x'), { code: 'ENOTFOUND' });
    if (outcome === 'auth') throw Object.assign(new Error('x'), { authenticationFailed: true });
    this.clock.now += outcome.connectedFor;
  }

  disconnect(): void {
    this.disconnects++;
    this.#release?.();
    this.#release = null;
  }
}

function setup(outcomes: Outcome[]) {
  const clock = { now: 0 };
  const delays: number[] = [];
  let supervisor: AccountSupervisor;
  const source = new ScriptedSource('alice@example.com', outcomes, clock, () => supervisor.stop());
  supervisor = new AccountSupervisor(source, async () => {}, {
    now: () => clock.now,
    random: () => 0.5, // pas d'aléa
    sleep: async (ms) => {
      delays.push(ms);
    },
  });
  return { supervisor, source, delays };
}

describe('reconnexion', () => {
  it('attend de plus en plus longtemps entre les échecs, jusqu’à 5 minutes', async () => {
    const { supervisor, delays } = setup(Array(12).fill('fail'));
    await supervisor.run();
    expect(delays).toEqual([1000, 2000, 4000, 8000, 16000, 32000, 64000, 128000, 256000, 300000, 300000, 300000]);
  });

  it('repart du délai minimal après une connexion stable', async () => {
    const { supervisor, delays } = setup(['fail', 'fail', 'fail', { connectedFor: 10 * 60_000 }, 'fail']);
    await supervisor.run();
    expect(delays).toEqual([1000, 2000, 4000, 1000, 1000]);
  });

  it('une connexion qui tombe aussitôt compte comme un échec', async () => {
    const { supervisor, delays } = setup([{ connectedFor: 1000 }, { connectedFor: 1000 }, { connectedFor: 1000 }]);
    await supervisor.run();
    expect(delays).toEqual([1000, 2000, 4000]);
  });

  it('espace au maximum les tentatives quand Gmail refuse les identifiants', async () => {
    const { supervisor, delays } = setup(['auth', 'auth']);
    await supervisor.run();
    expect(delays).toEqual([300000, 300000]);
  });

  it('ajoute un aléa de ±20 %', () => {
    const low = new AccountSupervisor({} as MailSource, async () => {}, { random: () => 0 });
    const high = new AccountSupervisor({} as MailSource, async () => {}, { random: () => 0.999 });
    expect(low.delayFor(4)).toBe(6400);
    expect(high.delayFor(4)).toBeGreaterThan(9500);
  });

  it('reconnectNow coupe la connexion et relance sans attendre', async () => {
    const clock = { now: 0 };
    let woke = false;
    const source = new ScriptedSource('alice@example.com', [], clock, () => {});
    const supervisor = new AccountSupervisor(source, async () => {}, {
      now: () => clock.now,
      sleep: (_ms, wake) => wake.then(() => void (woke = true)),
    });
    const running = supervisor.run();
    await Promise.resolve();
    supervisor.reconnectNow();
    await vi.waitFor(() => expect(source.attempts).toBe(2));
    expect(woke).toBe(true);
    supervisor.stop();
    await running;
  });

  it('la panne d’un compte ne bloque pas les autres', async () => {
    const broken = setup(Array(5).fill('fail'));
    const healthy = setup([{ connectedFor: 10 * 60_000 }]);
    await Promise.all([broken.supervisor.run(), healthy.supervisor.run()]);
    expect(broken.source.attempts).toBe(6);
    expect(healthy.source.attempts).toBe(2);
  });
});

describe('sortie de veille', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it('détecte un minuteur réveillé bien après l’heure prévue', () => {
    let now = 0;
    const onWake = vi.fn();
    const stop = watchForWake(onWake, { intervalMs: 10_000, toleranceMs: 20_000, now: () => now });

    now += 10_000;
    vi.advanceTimersByTime(10_000);
    expect(onWake).not.toHaveBeenCalled();

    // La machine dort 2 heures : le minuteur suivant arrive très en retard.
    now += 2 * 3600_000;
    vi.advanceTimersByTime(10_000);
    expect(onWake).toHaveBeenCalledTimes(1);
    stop();
  });
});

describe('position sauvegardée', () => {
  let dir: string;
  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), 'blink-state-'));
    process.env['BLINK_CONFIG_DIR'] = dir;
  });
  afterEach(() => {
    delete process.env['BLINK_CONFIG_DIR'];
    rmSync(dir, { recursive: true, force: true });
  });

  it('garde une position par compte, sans écraser les autres', () => {
    saveCursor('alice@example.com', { uidValidity: '7', lastUid: 10 });
    saveCursor('bob@example.org', { uidValidity: '3', lastUid: 99 });
    saveCursor('alice@example.com', { uidValidity: '7', lastUid: 11 });
    expect(loadState()).toEqual({
      'alice@example.com': { uidValidity: '7', lastUid: 11 },
      'bob@example.org': { uidValidity: '3', lastUid: 99 },
    });
    forgetCursor('alice@example.com');
    expect(Object.keys(loadState())).toEqual(['bob@example.org']);
  });
});
