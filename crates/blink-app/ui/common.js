// @ts-check
// Accès au processus principal de Blink et petits outils d'affichage.
// Aucune ressource distante n'est chargée.

/**
 * @typedef {'connected' | 'connecting' | 'retrying' | 'error' | 'paused'} AccountStatus
 * @typedef {{ email: string, status: AccountStatus, detail: string }} Account
 * @typedef {{ masked: string, from: string, account: string, time: string }} HistoryEntry
 * @typedef {{
 *   version: string,
 *   accounts: Account[],
 *   paused: boolean,
 *   autoCopy: boolean,
 *   clearAfterSeconds: number,
 *   autostart: boolean,
 *   history: HistoryEntry[],
 * }} UiState
 */

/** @type {{ core: { invoke: (cmd: string, args?: object) => Promise<any> }, event: { listen: (name: string, cb: (event: { payload: any }) => void) => Promise<() => void> } }} */
// @ts-ignore : injecté par Tauri (withGlobalTauri)
const tauri = window.__TAURI__;

/**
 * Demande au processus principal (le panneau la relaie).
 * @param {string} command
 * @param {object} [args]
 * @returns {Promise<any>}
 */
export function invoke(command, args) {
  return tauri.core.invoke('call', { command, args: args ?? null });
}

/** @returns {Promise<UiState>} */
export function getState() {
  return invoke('get_state');
}

/** Ferme le panneau (son processus s'arrête). */
export function closePanel() {
  return tauri.core.invoke('close_panel');
}

/**
 * @param {string} name
 * @param {(payload: any) => void} callback
 */
export function listen(name, callback) {
  return tauri.event.listen(name, (event) => callback(event.payload));
}

/**
 * Crée un élément avec ses attributs et ses enfants (texte échappé).
 * @param {string} tag
 * @param {Record<string, string | boolean | undefined>} [attrs]
 * @param {(Node | string | null | false)[]} [children]
 * @returns {HTMLElement}
 */
export function h(tag, attrs = {}, children = []) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === false || value === undefined) continue;
    el.setAttribute(key, value === true ? '' : value);
  }
  for (const child of children) {
    if (child) el.append(child);
  }
  return el;
}

/** Tracés des icônes (24 × 24, trait). */
const ICONS = {
  back: '<path d="M15 18l-6-6 6-6"/>',
  next: '<path d="M9 18l6-6-6-6"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  settings: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M15 5H7a2 2 0 0 0-2 2v8"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  pause: '<path d="M9 6v12M15 6v12"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z"/>',
  power: '<path d="M12 3v8"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/>',
  external: '<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>',
};

/**
 * Icône SVG (tracés fixes ci-dessus, jamais de texte venant d'ailleurs).
 * @param {keyof typeof ICONS} name
 */
export function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('class', 'i');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = ICONS[name];
  return svg;
}
