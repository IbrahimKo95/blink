import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createClipboard, type ClipboardApi } from '../src/output/clipboard.js';
import { createDelivery } from '../src/output/deliver.js';
import type { CodeNotification } from '../src/output/notify.js';
import { missingLinuxDependencies } from '../src/output/platform.js';

function fakeClipboard(): ClipboardApi & { value: string } {
  const api = {
    value: 'avant',
    read: async () => api.value,
    write: async (text: string) => {
      api.value = text;
    },
  };
  return api;
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe('presse-papiers', () => {
  it('copie le code puis l’efface après le délai', async () => {
    const api = fakeClipboard();
    await createClipboard(api).copy('482913', 60_000);
    expect(api.value).toBe('482913');
    await vi.advanceTimersByTimeAsync(59_000);
    expect(api.value).toBe('482913');
    await vi.advanceTimersByTimeAsync(1_000);
    expect(api.value).toBe('');
  });

  it('n’efface pas si le presse-papiers a changé entre-temps', async () => {
    const api = fakeClipboard();
    await createClipboard(api).copy('482913', 60_000);
    api.value = 'autre chose';
    await vi.advanceTimersByTimeAsync(60_000);
    expect(api.value).toBe('autre chose');
  });

  it('un nouveau code n’est pas effacé par le délai de l’ancien', async () => {
    const api = fakeClipboard();
    const clipboard = createClipboard(api);
    await clipboard.copy('111111', 60_000);
    await vi.advanceTimersByTimeAsync(30_000);
    await clipboard.copy('222222', 60_000);
    await vi.advanceTimersByTimeAsync(30_000);
    expect(api.value).toBe('222222');
    await vi.advanceTimersByTimeAsync(30_000);
    expect(api.value).toBe('');
  });

  it('efface tout de suite à l’arrêt', async () => {
    const api = fakeClipboard();
    const clipboard = createClipboard(api);
    await clipboard.copy('482913', 60_000);
    await clipboard.clearNow();
    expect(api.value).toBe('');
  });

  it('0 seconde : n’efface jamais', async () => {
    const api = fakeClipboard();
    await createClipboard(api).copy('482913', 0);
    await vi.advanceTimersByTimeAsync(3_600_000);
    expect(api.value).toBe('482913');
  });
});

describe('livraison', () => {
  const detected = { code: '482913', from: 'Nimbus', account: 'alice@example.com' };

  it('copie et notifie', async () => {
    const api = fakeClipboard();
    const notes: CodeNotification[] = [];
    await createDelivery({ autoCopy: true, clearAfterSeconds: 60 }, createClipboard(api), (n) => notes.push(n))(detected);
    expect(api.value).toBe('482913');
    expect(notes).toEqual([{ ...detected, copied: true }]);
  });

  it('autoCopy: false : notification seule', async () => {
    const api = fakeClipboard();
    const notes: CodeNotification[] = [];
    await createDelivery({ autoCopy: false, clearAfterSeconds: 60 }, createClipboard(api), (n) => notes.push(n))(detected);
    expect(api.value).toBe('avant');
    expect(notes).toEqual([{ ...detected, copied: false }]);
  });

  it('notifie même si le presse-papiers échoue', async () => {
    const broken: ClipboardApi = { read: async () => '', write: async () => { throw new Error('x'); } };
    const notes: CodeNotification[] = [];
    await createDelivery({ autoCopy: true, clearAfterSeconds: 60 }, createClipboard(broken), (n) => notes.push(n))(detected);
    expect(notes).toEqual([{ ...detected, copied: false }]);
  });
});

describe('dépendances Arch', () => {
  it('rien à vérifier sur Windows', () => {
    expect(missingLinuxDependencies({}, 'win32')).toEqual([]);
  });

  it('signale wl-clipboard et libnotify manquants sous Wayland', () => {
    expect(missingLinuxDependencies({ WAYLAND_DISPLAY: 'wayland-1', PATH: '/nulle/part' }, 'linux')).toEqual([
      'wl-clipboard',
      'libnotify',
    ]);
  });
});
