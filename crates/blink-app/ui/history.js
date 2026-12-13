// @ts-check
import { h, invoke, watchState } from './common.js';

const list = /** @type {HTMLElement} */ (document.getElementById('history'));
const message = /** @type {HTMLElement} */ (document.getElementById('message'));

/** @param {import('./common.js').UiState} state */
function render(state) {
  list.replaceChildren();
  if (state.history.length === 0) {
    list.append(h('div', { class: 'empty' }, ['Aucun code reçu depuis le lancement de Blink.']));
    return;
  }
  state.history.forEach((entry, index) => {
    const copy = h('button', { type: 'button', class: 'primary' }, ['Recopier']);
    copy.addEventListener('click', async () => {
      const ok = await invoke('copy_history', { index });
      message.textContent = ok ? 'Code recopié.' : 'Impossible de copier le code.';
      message.className = `message ${ok ? 'ok' : 'error'}`;
    });
    list.append(
      h('div', { class: 'row' }, [
        h('div', { class: 'grow' }, [
          h('div', { class: 'code' }, [entry.masked]),
          h('div', { class: 'detail' }, [`${entry.from} · ${entry.account} · ${entry.time}`]),
        ]),
        copy,
      ]),
    );
  });
}

watchState(render);
