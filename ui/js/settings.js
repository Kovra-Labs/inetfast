import { api, pickFolder } from './api.js';
import { t, setLanguage } from './i18n.js';

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];

let current = null;
let deps = {};
const dark = matchMedia('(prefers-color-scheme: dark)');

export const getSettings = () => current;

export async function saveSettings(s) {
  current = await api.saveSettings(s);
  return current;
}

export function applyTheme(theme) {
  localStorage.setItem('inetfast-theme', theme);
  const effective = theme === 'system' ? (dark.matches ? 'dark' : 'light') : theme;
  document.documentElement.dataset.theme = effective;
  $('#btn-theme use').setAttribute('href', effective === 'dark' ? '#i-sun' : '#i-moon');
}

export async function toggleTheme() {
  const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
  applyTheme(next);
  if (current) {
    try { current = await api.saveSettings({ ...current, theme: next }); } catch (e) { deps.toast?.(String(e), 'error'); }
  }
}

// ---------- form <-> object ----------
const getPath = (o, path) => path.split('.').reduce((a, k) => a?.[k], o);
function setPath(o, path, v) {
  const keys = path.split('.');
  const last = keys.pop();
  keys.reduce((a, k) => (a[k] ??= {}), o)[last] = v;
}

function fillForm(s) {
  const form = $('#form-settings');
  for (const el of $$('[name]', form)) {
    const name = el.name;
    let v;
    if (name === 'engine.proxy.mode') v = s.engine.proxy.mode;
    else if (name === 'engine.proxy.url') v = s.engine.proxy.url || '';
    else if (name === 'browser.extra_extension_ids') v = (s.browser.extra_extension_ids || []).join('\n');
    else v = getPath(s, name);
    if (el.type === 'checkbox') el.checked = !!v;
    else el.value = v ?? '';
  }
  syncProxy();
}

function readForm() {
  const s = structuredClone(current);
  for (const el of $$('#form-settings [name]')) {
    const name = el.name;
    if (name.startsWith('engine.proxy.') || name === 'browser.extra_extension_ids') continue;
    const v = el.type === 'checkbox' ? el.checked : el.type === 'number' ? Math.max(0, Math.floor(Number(el.value) || 0)) : el.value;
    setPath(s, name, v);
  }
  const mode = $('[name="engine.proxy.mode"]').value;
  const url = $('[name="engine.proxy.url"]').value.trim();
  s.engine.proxy = mode === 'custom' ? { mode, url } : { mode };
  s.browser.extra_extension_ids = $('[name="browser.extra_extension_ids"]').value.split(/\s+/).filter(Boolean);
  return s;
}

function syncProxy() {
  const custom = $('[name="engine.proxy.mode"]').value === 'custom';
  const url = $('[name="engine.proxy.url"]');
  url.disabled = !custom;
  url.required = custom;
}

// ---------- browser integration ----------
function renderBrowsers(list) {
  const ul = $('#browser-list');
  ul.replaceChildren(...list.filter((b) => b.installed || b.registered).map((b) => {
    const li = document.createElement('li');
    const name = document.createElement('span');
    name.textContent = b.name;
    const st = document.createElement('span');
    st.textContent = t(b.registered ? 'Connected' : 'Not registered');
    st.className = b.registered ? 'ok' : 'muted';
    li.append(name, st);
    return li;
  }));
  if (!ul.children.length) {
    const li = document.createElement('li');
    li.textContent = t('No supported browser profile found.');
    ul.append(li);
  }
}

// ---------- dialog ----------
export async function openSettings(tab = 'general') {
  current = await api.getSettings();
  fillForm(current);
  $('#set-error').hidden = true;
  switchTab(tab);
  $('#dlg-settings').showModal();
  api.browserStatus().then(renderBrowsers).catch(() => {});
}

function switchTab(tab) {
  $$('.tabs [data-tab]').forEach((b) => {
    const on = b.dataset.tab === tab;
    b.classList.toggle('active', on);
    b.setAttribute('aria-selected', on);
  });
  $$('.pane').forEach((p) => p.classList.toggle('active', p.dataset.pane === tab));
}

export async function initSettings(info, d) {
  deps = d;
  current = await api.getSettings();
  applyTheme(current.theme);
  dark.addEventListener('change', () => { if (current?.theme === 'system') applyTheme('system'); });

  $('#about-version').textContent = `v${info.version}`;
  $('#about-config').textContent = info.configDir;

  $$('.tabs [data-tab]').forEach((b) => { b.onclick = () => switchTab(b.dataset.tab); });
  $('[name="engine.proxy.mode"]').onchange = syncProxy;
  $('[name="theme"]').onchange = (e) => applyTheme(e.target.value);
  $('[name="language"]').onchange = (e) => setLanguage(e.target.value);
  $('#btn-changelog').onclick = () => deps.showChangelog();
  $('#set-browse').onclick = async () => {
    const input = $('[name="engine.download_dir"]');
    const dir = await pickFolder(input.value);
    if (dir) input.value = dir;
  };

  $('#form-settings').addEventListener('submit', async (e) => {
    e.preventDefault();
    const err = $('#set-error');
    const form = e.target;
    if (!form.checkValidity()) {
      // Show the first invalid field's pane.
      const bad = form.querySelector(':invalid');
      switchTab(bad.closest('.pane').dataset.pane);
      bad.reportValidity();
      return;
    }
    try {
      current = await api.saveSettings(readForm());
      applyTheme(current.theme);
      setLanguage(current.language);
      $('#dlg-settings').close();
      deps.toast(t('Settings saved'), 'success');
    } catch (ex) {
      err.textContent = String(ex);
      err.hidden = false;
    }
  });
  $('#dlg-settings').addEventListener('close', () => {
    applyTheme(current.theme);
    setLanguage(current.language);
  });

  $('#btn-register').onclick = async () => {
    try { renderBrowsers(await api.registerBrowsers()); deps.toast(t('Browsers registered'), 'success'); }
    catch (e) { deps.toast(String(e), 'error'); }
  };
  $('#btn-unregister').onclick = async () => {
    try { renderBrowsers(await api.unregisterBrowsers()); } catch (e) { deps.toast(String(e), 'error'); }
  };
  $('#btn-ext-folder').onclick = () => api.openExtensionDir().catch((e) => deps.toast(String(e), 'error'));
  $('#btn-check-update').onclick = async () => {
    const st = $('#update-status');
    st.textContent = t('Checking…');
    const found = await deps.checkForUpdates(false);
    st.textContent = found ? t('Update available') : '';
  };
  $('#btn-reset').onclick = async () => {
    const ok = await window.__TAURI__.dialog.ask(t('Reset all settings to their defaults?'), { title: 'iNetFast', kind: 'warning' });
    if (!ok) return;
    current = await api.resetSettings();
    fillForm(current);
    applyTheme(current.theme);
    setLanguage(current.language);
    deps.toast(t('Settings reset'), 'success');
  };
  return current;
}
