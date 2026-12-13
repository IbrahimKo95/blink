// @ts-check
// Accès aux commandes de Blink. Aucune ressource distante n'est chargée.

/**
 * @typedef {{ email: string, status: 'connected' | 'connecting' | 'retrying' | 'error' | 'paused', detail: string }} Account
 * @typedef {{ masked: string, from: string, account: string, time: string }} HistoryEntry
 * @typedef {{
 *   accounts: Account[],
 *   paused: boolean,
 *   autoCopy: boolean,
 *   clearAfterSeconds: number,
 *   autostart: boolean,
 *   history: HistoryEntry[],
 * }} UiState
 */

/** @type {{ core: { invoke: (cmd: string, args?: object) => Promise<any> }, event: { listen: (name: string, cb: () => void) => Promise<() => void> } }} */
// @ts-ignore : injecté par Tauri (withGlobalTauri)
const tauri = window.__TAURI__;

/**
 * @template T
 * @param {string} command
 * @param {object} [args]
 * @returns {Promise<T>}
 */
export function invoke(command, args) {
  // La fenêtre relaie chaque demande au processus principal de Blink.
  return tauri.core.invoke('call', { command, args: args ?? null });
}

/** @returns {Promise<UiState>} */
export function getState() {
  return invoke('get_state');
}

/**
 * Rappelle `render` à chaque changement d'état (connexion, code reçu…).
 * @param {(state: UiState) => void} render
 */
export async function watchState(render) {
  const refresh = async () => render(await getState());
  await tauri.event.listen('state-changed', refresh);
  await refresh();
}

/**
 * Crée un élément avec ses attributs et ses enfants (texte échappé).
 * @param {string} tag
 * @param {Record<string, string | boolean>} [attrs]
 * @param {(Node | string)[]} [children]
 */
export function h(tag, attrs = {}, children = []) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === false) continue;
    el.setAttribute(key, value === true ? '' : value);
  }
  el.append(...children);
  return el;
}
