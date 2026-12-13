import { existsSync } from 'node:fs';
import { delimiter, join } from 'node:path';

/**
 * Sur Linux, le presse-papiers Wayland passe par wl-clipboard (wl-copy,
 * wl-paste) et les notifications par libnotify (notify-send).
 * Renvoie la liste des paquets manquants, vide sur Windows.
 */
export function missingLinuxDependencies(
  env: NodeJS.ProcessEnv = process.env,
  platform: NodeJS.Platform = process.platform,
): string[] {
  if (platform !== 'linux') return [];
  const missing: string[] = [];
  if (env['WAYLAND_DISPLAY'] && !(onPath('wl-copy', env) && onPath('wl-paste', env))) {
    missing.push('wl-clipboard');
  }
  if (!onPath('notify-send', env)) missing.push('libnotify');
  return missing;
}

function onPath(command: string, env: NodeJS.ProcessEnv): boolean {
  return (env['PATH'] ?? '')
    .split(delimiter)
    .filter(Boolean)
    .some((dir) => existsSync(join(dir, command)));
}
