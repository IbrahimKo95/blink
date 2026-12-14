// @ts-check
// Panneau de Blink : accueil (codes récents, comptes), ajout d'un compte,
// détail d'un compte, paramètres.
import { closePanel, getState, h, icon, invoke, listen } from './common.js';

/** @typedef {'home' | 'add' | 'account' | 'settings'} View */

/** @param {string} id */
const $ = (id) => /** @type {HTMLElement} */ (document.getElementById(id));
const input = (/** @type {string} */ id) => /** @type {HTMLInputElement} */ ($(id));

/** @type {import('./common.js').UiState | null} */
let state = null;
/** @type {View} */
let view = 'home';
/** Compte affiché dans la vue « compte » ou dont on change le mot de passe. */
let selected = '';
/** Vue à laquelle revenir depuis « ajouter ». */
/** @type {View} */
let addReturn = 'home';
let confirmingDelete = false;
let busy = false;
/** Ligne de code venant d'être recopiée, et son minuteur. */
let copiedIndex = -1;
let copiedTimer = 0;

// Navigation ----------------------------------------------------------------

/** @param {View} next */
function show(next) {
  view = next;
  confirmingDelete = false;
  for (const section of document.querySelectorAll('[data-view]')) {
    /** @type {HTMLElement} */ (section).hidden = section.getAttribute('data-view') !== next;
  }
  render();
  if (next === 'add') {
    (selected && addReturn === 'account' ? input('password') : input('email')).focus();
  }
}

function back() {
  if (view === 'add') show(addReturn);
  else if (view === 'home') closePanel();
  else show('home');
}

/** @param {string} email */
function openAccount(email) {
  selected = email;
  show('account');
}

/** @param {string} [email] Compte dont on remplace le mot de passe. */
function openAdd(email) {
  selected = email ?? '';
  addReturn = email ? 'account' : 'home';
  const form = /** @type {HTMLFormElement} */ ($('add-form'));
  form.reset();
  input('email').value = selected;
  input('email').readOnly = Boolean(email);
  $('add-title').textContent = email ? 'Nouveau mot de passe' : 'Ajouter un compte';
  $('add-submit').textContent = email ? 'Enregistrer' : 'Ajouter';
  say($('add-message'), '', false);
  show('add');
}

// Affichage -----------------------------------------------------------------

/**
 * @param {HTMLElement} el
 * @param {string} text
 * @param {boolean} error
 */
function say(el, text, error) {
  el.textContent = text;
  el.classList.toggle('error', error);
}

/** @param {import('./common.js').UiState} s */
function overall(s) {
  if (s.accounts.length === 0) return { cls: '', text: 'Aucun compte' };
  if (s.paused) return { cls: '', text: 'En pause' };
  if (s.accounts.some((a) => a.status === 'error')) return { cls: 'error', text: 'Action requise' };
  if (s.accounts.some((a) => a.status !== 'connected')) return { cls: 'connecting', text: 'Connexion…' };
  return { cls: 'connected', text: 'Actif' };
}

function render() {
  if (!state) return;
  if (view === 'home') renderHome(state);
  if (view === 'account') renderAccount(state);
  if (view === 'settings') renderSettings(state);
}

/** @param {import('./common.js').UiState} s */
function renderHome(s) {
  const status = overall(s);
  $('home-status').replaceChildren(h('span', { class: `dot ${status.cls}` }), status.text);

  const codes = $('codes');
  codes.replaceChildren();
  if (s.history.length === 0) {
    codes.append(h('li', { class: 'empty' }, ['Aucun code reçu pour l’instant.']));
  }
  s.history.forEach((entry, index) => {
    const done = index === copiedIndex;
    const row = h('button', { type: 'button', class: 'row', title: 'Recopier ce code' }, [
      h('div', { class: 'main' }, [
        h('div', { class: 'title code' }, [entry.masked]),
        h('div', { class: 'sub' }, [`${entry.from} · ${entry.time}`]),
      ]),
      h('span', { class: done ? 'trail done' : 'trail' }, done ? [icon('check'), 'Copié'] : [icon('copy')]),
    ]);
    row.addEventListener('click', () => copy(index));
    codes.append(h('li', {}, [row]));
  });

  const accounts = $('accounts');
  accounts.replaceChildren();
  for (const account of s.accounts) {
    const row = h('button', { type: 'button', class: 'row' }, [
      h('span', { class: 'lead' }, [h('span', { class: `dot ${account.status}` })]),
      h('div', { class: 'main' }, [
        h('div', { class: 'title' }, [account.email]),
        h('div', { class: 'sub' }, [capitalize(account.detail)]),
      ]),
      h('span', { class: 'trail' }, [icon('next')]),
    ]);
    row.addEventListener('click', () => openAccount(account.email));
    accounts.append(h('li', {}, [row]));
  }
  const add = h('button', { type: 'button', class: 'row compact muted' }, [
    h('span', { class: 'lead' }, [icon('plus')]),
    h('div', { class: 'main' }, [h('div', { class: 'title' }, ['Ajouter un compte'])]),
  ]);
  add.addEventListener('click', () => openAdd());
  accounts.append(h('li', {}, [add]));

  const pause = $('pause');
  pause.replaceChildren(icon(s.paused ? 'play' : 'pause'), s.paused ? 'Reprendre' : 'Mettre en pause');
  /** @type {HTMLButtonElement} */ (pause).disabled = s.accounts.length === 0;
}

/** @param {import('./common.js').UiState} s */
function renderAccount(s) {
  const account = s.accounts.find((a) => a.email === selected);
  if (!account) {
    show('home');
    return;
  }
  const change = h('button', { type: 'button', class: 'row compact' }, [
    h('div', { class: 'main' }, [h('div', { class: 'title' }, ['Changer le mot de passe d’application'])]),
    h('span', { class: 'trail' }, [icon('next')]),
  ]);
  change.addEventListener('click', () => openAdd(account.email));

  const remove = h('button', { type: 'button', class: 'row compact danger' }, [
    h('div', { class: 'main' }, [h('div', { class: 'title' }, ['Supprimer le compte'])]),
  ]);
  remove.addEventListener('click', () => {
    confirmingDelete = true;
    render();
  });

  /** @type {HTMLElement | null} */
  let confirm = null;
  if (confirmingDelete) {
    const cancel = h('button', { type: 'button', class: 'text-btn' }, ['Annuler']);
    cancel.addEventListener('click', () => {
      confirmingDelete = false;
      render();
    });
    const ok = h('button', { type: 'button', class: 'btn danger' }, ['Supprimer']);
    ok.addEventListener('click', async () => {
      try {
        await invoke('remove_account', { email: account.email });
        show('home');
      } catch (error) {
        confirmingDelete = false;
        render();
        alertIn($('account-body'), String(error));
      }
    });
    confirm = h('div', { class: 'confirm', role: 'alertdialog', 'aria-label': 'Supprimer le compte' }, [
      h('p', {}, [
        'Blink arrêtera de surveiller ce compte et retirera son mot de passe du trousseau. ',
        'Pense aussi à le révoquer dans ton compte Google.',
      ]),
      h('div', { class: 'actions' }, [cancel, ok]),
    ]);
  }

  $('account-body').replaceChildren(...[
    h('div', { class: 'account-card' }, [
      h('div', { class: 'title' }, [account.email]),
      h('div', { class: 'status' }, [h('span', { class: `dot ${account.status}` }), capitalize(account.detail)]),
    ]),
    h('div', { class: 'divider' }),
    change,
    confirmingDelete ? null : remove,
    confirm,
  ].filter((x) => x !== null));
  if (confirm) /** @type {HTMLElement} */ (confirm.querySelector('.btn'))?.focus();
}

/** @param {import('./common.js').UiState} s */
function renderSettings(s) {
  input('auto-copy').checked = s.autoCopy;
  input('autostart').checked = s.autostart;
  const segmented = $('clear-after');
  segmented.classList.toggle('disabled', !s.autoCopy);
  for (const button of segmented.querySelectorAll('button')) {
    button.setAttribute('aria-pressed', String(Number(button.dataset.seconds) === s.clearAfterSeconds));
  }
  $('version').textContent = `Version ${s.version}`;
  $('quit').replaceChildren(icon('power'), 'Quitter Blink');
}

/**
 * @param {HTMLElement} container
 * @param {string} text
 */
function alertIn(container, text) {
  container.append(h('p', { class: 'message error', role: 'alert' }, [text]));
}

/** @param {string} text */
function capitalize(text) {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

async function refresh() {
  state = await getState();
  render();
}

// Actions -------------------------------------------------------------------

/** @param {number} index */
async function copy(index) {
  if (!(await invoke('copy_history', { index }))) return;
  copiedIndex = index;
  clearTimeout(copiedTimer);
  copiedTimer = window.setTimeout(() => {
    copiedIndex = -1;
    render();
  }, 1500);
  render();
}

async function submitAccount() {
  if (busy) return;
  const email = input('email').value.trim();
  const password = input('password').value;
  const message = $('add-message');
  if (!email || !password) {
    say(message, 'Renseigne l’adresse et le mot de passe d’application.', true);
    return;
  }
  busy = true;
  const submit = /** @type {HTMLButtonElement} */ ($('add-submit'));
  submit.disabled = true;
  say(message, 'Vérification de la connexion…', false);
  try {
    await invoke('add_account', { email, password });
    input('password').value = '';
    await refresh();
    if (addReturn === 'account') show('account');
    else show('home');
  } catch (error) {
    say(message, String(error), true);
  } finally {
    // Le mot de passe ne reste pas dans la page.
    input('password').value = '';
    busy = false;
    submit.disabled = false;
  }
}

/** @param {object} options */
async function saveOptions(options) {
  if (!state) return;
  try {
    await invoke('set_options', {
      autoCopy: state.autoCopy,
      clearAfterSeconds: state.clearAfterSeconds,
      ...options,
    });
    say($('settings-message'), '', false);
  } catch (error) {
    say($('settings-message'), String(error), true);
  }
  await refresh();
}

// Événements ----------------------------------------------------------------

for (const button of document.querySelectorAll('.back')) {
  if (button.classList.contains('icon-btn')) button.append(icon('back'));
  button.addEventListener('click', back);
}
$('open-settings').append(icon('settings'));
$('open-settings').addEventListener('click', () => show('settings'));
$('pause').addEventListener('click', async () => {
  if (!state) return;
  await invoke('set_paused', { paused: !state.paused });
  await refresh();
});
$('app-passwords').append(icon('external'));
$('app-passwords').addEventListener('click', () => invoke('open_app_passwords'));
$('add-submit').addEventListener('click', submitAccount);
$('add-form').addEventListener('submit', (event) => {
  event.preventDefault();
  submitAccount();
});
input('auto-copy').addEventListener('change', () => saveOptions({ autoCopy: input('auto-copy').checked }));
for (const button of $('clear-after').querySelectorAll('button')) {
  button.addEventListener('click', () => saveOptions({ clearAfterSeconds: Number(button.dataset.seconds) }));
}
input('autostart').addEventListener('change', async () => {
  try {
    await invoke('set_autostart', { enabled: input('autostart').checked });
    say($('settings-message'), '', false);
  } catch (error) {
    say($('settings-message'), String(error), true);
  }
  await refresh();
});
$('quit').addEventListener('click', () => invoke('quit'));

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') {
    event.preventDefault();
    back();
  }
});

// Comme un menu : un clic ailleurs ferme le panneau. Sauf pendant l'ajout d'un
// compte, où l'on va chercher le mot de passe dans le navigateur. Seulement
// après un vrai passage au premier plan : à l'ouverture, Windows peut rendre
// le focus un instant à la fenêtre précédente.
let focusedAt = document.hasFocus() ? performance.now() : 0;
window.addEventListener('focus', () => {
  focusedAt = performance.now();
});
window.addEventListener('blur', () => {
  const settled = focusedAt > 0 && performance.now() - focusedAt > 300;
  const stay = new URLSearchParams(location.search).has('stay');
  if (settled && !stay && view !== 'add') closePanel();
});

listen('state-changed', refresh);
listen('navigate', (/** @type {View} */ next) => (next === 'add' ? openAdd() : show(next)));

const initial = /** @type {View} */ (location.hash.slice(1) || 'home');
refresh().then(() => (initial === 'add' ? openAdd() : show(initial)));
