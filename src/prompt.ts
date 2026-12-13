import { createInterface } from 'node:readline';

/**
 * Demande une valeur sans l'afficher (une étoile par caractère).
 * Hors terminal (entrée redirigée), lit simplement une ligne.
 */
export function promptHidden(question: string): Promise<string> {
  const stdin = process.stdin;
  const stdout = process.stderr;

  if (!stdin.isTTY) {
    return new Promise((resolve) => {
      const rl = createInterface({ input: stdin });
      stdout.write(question);
      rl.once('line', (line) => {
        // resolve avant close : close() émet 'close' immédiatement.
        resolve(line);
        rl.close();
      });
      rl.once('close', () => resolve(''));
    });
  }

  return new Promise((resolve, reject) => {
    let value = '';
    stdout.write(question);
    stdin.setRawMode(true);
    stdin.resume();
    stdin.setEncoding('utf8');

    const finish = (): void => {
      stdin.setRawMode(false);
      stdin.pause();
      stdin.off('data', onData);
      stdout.write('\n');
    };

    const onData = (chunk: string): void => {
      for (const ch of chunk) {
        if (ch === '\r' || ch === '\n') {
          finish();
          resolve(value);
          return;
        }
        if (ch === '\u0003') {
          finish();
          reject(new Error('Saisie annulée.'));
          return;
        }
        if (ch === '\u007f' || ch === '\b') {
          if (value.length > 0) {
            value = value.slice(0, -1);
            stdout.write('\b \b');
          }
          continue;
        }
        if (ch < ' ') continue;
        value += ch;
        stdout.write('*');
      }
    };

    stdin.on('data', onData);
  });
}
