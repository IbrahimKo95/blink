import clipboardy from 'clipboardy';

export interface ClipboardApi {
  read(): Promise<string>;
  write(text: string): Promise<void>;
}

export interface TemporaryClipboard {
  /** Copie le code, puis l'efface après `clearAfterMs` s'il est toujours là (0 : jamais). */
  copy(code: string, clearAfterMs: number): Promise<void>;
  /** Efface tout de suite les codes encore présents (à l'arrêt de Blink). */
  clearNow(): Promise<void>;
}

export function createClipboard(api: ClipboardApi = clipboardy): TemporaryClipboard {
  const pending = new Map<string, NodeJS.Timeout>();

  const clearIfStill = async (code: string): Promise<void> => {
    pending.delete(code);
    try {
      // Ne touche pas au presse-papiers si l'utilisateur a copié autre chose depuis.
      if ((await api.read()) === code) await api.write('');
    } catch {
      // Presse-papiers indisponible : rien à effacer.
    }
  };

  return {
    async copy(code, clearAfterMs) {
      await api.write(code);
      const previous = pending.get(code);
      if (previous) clearTimeout(previous);
      if (clearAfterMs > 0) {
        const timer = setTimeout(() => void clearIfStill(code), clearAfterMs);
        pending.set(code, timer);
      }
    },
    async clearNow() {
      const codes = [...pending.keys()];
      for (const code of codes) {
        clearTimeout(pending.get(code));
        await clearIfStill(code);
      }
    },
  };
}
