// @ts-check
import { getState, h, invoke, watchState } from './common.js';

/** @param {string} id */
const $ = (id) => /** @type {HTMLElement} */ (document.getElementById(id));

const accountsEl = $('accounts');
const form = /** @type {HTMLFormElement} */ ($('add-form'));
const emailInput = /** @type {HTMLInputElement} */ ($('email'));
const passwordInput = /** @type {HTMLInputElement} */ ($('password'));
const submit = /** @type {HTMLButtonElement} */ ($('submit'));
const formMessage = $('form-message');
const formTitle = $('form-title');
const autoCopy = /** @type {HTMLInputElement} */ ($('auto-copy'));
const clearAfter = /** @type {HTMLSelectElement} */ ($('clear-after'));
const autostart = /** @type {HTMLInputElement} */ ($('autostart'));
const optionsMessage = $('options-message');

/** Compte dont la suppression attend une confirmation. */
let confirming = '';

/** @param {HTMLElement} el @param {string} text @param {'ok' | 'error' | ''} kind */
function say(el, text, kind) {
  el.textContent = text;
  el.className = `message ${kind}`;
}

/** @param {import('./common.js').UiState} state */
function render(state) {
  $('paused').hidden = !state.paused;

  accountsEl.replaceChildren();
  if (state.accounts.length === 0) {
    accountsEl.append(h('div', { class: 'empty' }, ['Aucun compte pour l’instant.']));
  }
  for (const account of state.accounts) {
    const replace = h('button', { type: 'button' }, ['Mot de passe']);
    replace.addEventListener('click', () => {
      emailInput.value = account.email;
      formTitle.textContent = `Nouveau mot de passe pour ${account.email}`;
      passwordInput.focus();
    });

    const remove = h('button', { type: 'button', class: confirming === account.email ? 'danger confirm' : 'danger' }, [
      confirming === account.email ? 'Confirmer' : 'Supprimer',
    ]);
    remove.addEventListener('click', async () => {
      if (confirming !== account.email) {
        confirming = account.email;
        render(await getState());
        // Sans second clic, la demande de confirmation s'annule.
        setTimeout(async () => {
          if (confirming === account.email) {
            confirming = '';
            render(await getState());
          }
        }, 4000);
        return;
      }
      confirming = '';
      try {
        await invoke('remove_account', { email: account.email });
      } catch (error) {
        say(formMessage, String(error), 'error');
      }
      render(await getState());
    });

    accountsEl.append(
      h('div', { class: 'row' }, [
        h('span', { class: `dot ${account.status}`, 'aria-hidden': 'true' }),
        h('div', { class: 'grow' }, [
          h('div', { class: 'email' }, [account.email]),
          h('div', { class: 'detail' }, [account.detail]),
        ]),
        replace,
        remove,
      ]),
    );
  }

  autoCopy.checked = state.autoCopy;
  clearAfter.value = String(state.clearAfterSeconds);
  if (!clearAfter.value) clearAfter.value = '60';
  autostart.checked = state.autostart;
}

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  submit.disabled = true;
  say(formMessage, 'Test de la connexion…', '');
  try {
    const result = await invoke('add_account', { email: emailInput.value, password: passwordInput.value });
    say(formMessage, String(result), 'ok');
    form.reset();
    formTitle.textContent = 'Ajouter un compte Gmail';
  } catch (error) {
    say(formMessage, String(error), 'error');
  } finally {
    // Le mot de passe ne reste pas dans la page.
    passwordInput.value = '';
    submit.disabled = false;
    render(await getState());
  }
});

$('app-passwords').addEventListener('click', () => invoke('open_app_passwords'));

async function saveOptions() {
  try {
    await invoke('set_options', { autoCopy: autoCopy.checked, clearAfterSeconds: Number(clearAfter.value) });
    say(optionsMessage, 'Enregistré.', 'ok');
  } catch (error) {
    say(optionsMessage, String(error), 'error');
  }
}
autoCopy.addEventListener('change', saveOptions);
clearAfter.addEventListener('change', saveOptions);
autostart.addEventListener('change', async () => {
  try {
    await invoke('set_autostart', { enabled: autostart.checked });
    say(optionsMessage, 'Enregistré.', 'ok');
  } catch (error) {
    autostart.checked = !autostart.checked;
    say(optionsMessage, String(error), 'error');
  }
});

watchState(render);
