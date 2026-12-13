import { describeError, log } from './log.js';
import type { MailHandler, MailSource } from './sources/MailSource.js';

export interface SupervisorOptions {
  minDelayMs?: number;
  maxDelayMs?: number;
  /** En dessous de cette durée, une connexion qui tombe compte comme un échec. */
  stableAfterMs?: number;
  now?: () => number;
  random?: () => number;
  /** Attente interruptible (remplaçable dans les tests). */
  sleep?: (ms: number, wake: Promise<void>) => Promise<void>;
}

/**
 * Garde un compte connecté : reconnexion automatique après une coupure ou une
 * veille, avec un délai croissant (1 s, 2 s, 4 s… jusqu'à 5 min).
 * La panne d'un compte n'affecte pas les autres : chaque compte a le sien.
 */
export class AccountSupervisor {
  readonly #source: MailSource;
  readonly #handler: MailHandler;
  readonly #minDelay: number;
  readonly #maxDelay: number;
  readonly #stableAfter: number;
  readonly #now: () => number;
  readonly #random: () => number;
  readonly #sleep: (ms: number, wake: Promise<void>) => Promise<void>;
  #stopped = false;
  #wake: () => void = () => {};
  #wakeSignal: Promise<void> = Promise.resolve();

  constructor(source: MailSource, handler: MailHandler, options: SupervisorOptions = {}) {
    this.#source = source;
    this.#handler = handler;
    this.#minDelay = options.minDelayMs ?? 1000;
    this.#maxDelay = options.maxDelayMs ?? 5 * 60 * 1000;
    this.#stableAfter = options.stableAfterMs ?? 60 * 1000;
    this.#now = options.now ?? Date.now;
    this.#random = options.random ?? Math.random;
    this.#sleep = options.sleep ?? defaultSleep;
    this.#resetWake();
  }

  get account(): string {
    return this.#source.account;
  }

  async run(): Promise<void> {
    let failures = 0;
    while (!this.#stopped) {
      const startedAt = this.#now();
      let authFailed = false;
      try {
        log.info(`${this.account} : connexion…`);
        await this.#source.watch(this.#handler, () => {
          log.info(`${this.account} : connecté, en attente de mails`);
        });
        if (this.#stopped) break;
        log.warn(`${this.account} : connexion perdue`);
        failures = this.#now() - startedAt >= this.#stableAfter ? 0 : failures + 1;
      } catch (error) {
        if (this.#stopped) break;
        const reason = describeError(error);
        authFailed = reason === 'authentification refusée';
        log.warn(
          authFailed
            ? `${this.account} : ${reason}. Si le mot de passe d'application a été révoqué : blink add ${this.account}`
            : `${this.account} : échec de connexion (${reason})`,
        );
        failures++;
      }

      // Identifiants refusés : on espace au maximum pour ne pas faire bloquer le compte.
      const delay = authFailed ? this.#maxDelay : this.delayFor(failures);
      log.info(`${this.account} : nouvelle tentative dans ${Math.round(delay / 1000)} s`);
      await this.#sleep(delay, this.#wakeSignal);
      this.#resetWake();
    }
  }

  /** Délai avant la tentative suivante, avec ±20 % d'aléa pour étaler les comptes. */
  delayFor(failures: number): number {
    if (failures <= 0) return this.#minDelay;
    const base = Math.min(this.#maxDelay, this.#minDelay * 2 ** (failures - 1));
    const jitter = 1 + (this.#random() * 0.4 - 0.2);
    return Math.min(this.#maxDelay, Math.round(base * jitter));
  }

  /** Après une sortie de veille : coupe la connexion (sans doute morte) et reconnecte tout de suite. */
  reconnectNow(): void {
    this.#source.disconnect();
    this.#wake();
  }

  stop(): void {
    this.#stopped = true;
    this.#source.disconnect();
    this.#wake();
  }

  #resetWake(): void {
    this.#wakeSignal = new Promise((resolve) => {
      this.#wake = resolve;
    });
  }
}

function defaultSleep(ms: number, wake: Promise<void>): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, ms);
    void wake.then(() => {
      clearTimeout(timer);
      resolve();
    });
  });
}

/**
 * Détecte une sortie de veille : un minuteur régulier qui se réveille bien plus
 * tard que prévu signifie que la machine était suspendue.
 */
export function watchForWake(
  onWake: () => void,
  options: { intervalMs?: number; toleranceMs?: number; now?: () => number } = {},
): () => void {
  const interval = options.intervalMs ?? 10_000;
  const tolerance = options.toleranceMs ?? 20_000;
  const now = options.now ?? Date.now;
  let last = now();
  const timer = setInterval(() => {
    const current = now();
    if (current - last > interval + tolerance) onWake();
    last = current;
  }, interval);
  timer.unref();
  return () => clearInterval(timer);
}
