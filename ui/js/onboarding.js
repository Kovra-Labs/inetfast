// First-run guide: install/check the extension in every detected browser.
import { api, listen } from './api.js';
import { t, translateTree } from './i18n.js';

const $ = (s, el = document) => el.querySelector(s);

const CHROMIUM_URL = {
  'Google Chrome': 'chrome://extensions',
  Chromium: 'chrome://extensions',
  'Microsoft Edge': 'edge://extensions',
  Brave: 'brave://extensions',
  Vivaldi: 'vivaldi://extensions',
  Opera: 'opera://extensions',
};
const FIREFOX = new Set(['Firefox', 'Firefox (Snap)', 'LibreWolf']);

let deps = {};
let info = {};
let pollTimer = null;

function browsersToShow(list) {
  const found = list.filter((b) => b.installed);
  if (found.length) return found;
  // Nothing detected: show one generic entry per browser family.
  return [{ name: 'Chrome / Edge / Brave / Opera / Vivaldi', generic: true }, { name: 'Firefox' }];
}

function item(b) {
  const firefox = FIREFOX.has(b.name);
  const li = $(firefox ? '#tpl-onb-firefox' : '#tpl-onb-chromium').content.firstElementChild.cloneNode(true);
  translateTree(li);
  li.dataset.family = firefox ? 'firefox' : 'chromium';
  $('.onb-name', li).textContent = b.name;
  if (!firefox) {
    const url = b.generic ? 'chrome://extensions' : CHROMIUM_URL[b.name] || 'chrome://extensions';
    $('.onb-url', li).textContent = url;
    $('[data-copy-url]', li).onclick = () => copy(url);
    $('.onb-dir', li).textContent = info.extensionDir || t('Extension folder not found');
    $('[data-open-dir]', li).onclick = () => api.openExtensionDir().catch((e) => deps.toast(String(e), 'error'));
    $('[data-copy-dir]', li).onclick = () => copy(info.extensionDir || '');
  } else {
    $('[data-open-amo]', li).onclick = () => api.openFirefoxAddon().catch((e) => deps.toast(String(e), 'error'));
  }
  return li;
}

async function copy(text) {
  try { await navigator.clipboard.writeText(text); deps.toast(t('Copied'), 'success'); }
  catch { deps.toast(t('Could not copy'), 'error'); }
}

function applyStatus(seen) {
  for (const li of document.querySelectorAll('#onb-list .onb-item')) {
    const ok = !!seen?.[li.dataset.family];
    const st = $('.onb-status', li);
    st.textContent = t(ok ? 'Extension connected' : 'Not detected yet');
    st.classList.toggle('ok', ok);
  }
}

const refreshStatus = () => api.extensionStatus().then(applyStatus).catch(() => {});

export async function openOnboarding() {
  const list = await api.browserStatus().catch(() => []);
  $('#onb-list').replaceChildren(...browsersToShow(list).map(item));
  $('#onb-clipboard').checked = !!deps.getSettings()?.clipboard_monitor;
  await refreshStatus();
  const dlg = $('#dlg-onboard');
  if (!dlg.open) dlg.showModal();
  clearInterval(pollTimer);
  pollTimer = setInterval(refreshStatus, 2000);
}

export async function initOnboarding(appInfo, d) {
  info = appInfo;
  deps = d;
  const dlg = $('#dlg-onboard');
  dlg.addEventListener('close', () => clearInterval(pollTimer));
  $('#form-onboard').addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      const s = deps.getSettings();
      const want = $('#onb-clipboard').checked;
      if (s && s.clipboard_monitor !== want) await deps.saveSettings({ ...s, clipboard_monitor: want });
      await api.finishOnboarding();
      dlg.close();
    } catch (ex) {
      deps.toast(String(ex), 'error');
    }
  });
  $('#btn-setup-guide').onclick = () => { $('#dlg-settings').close(); openOnboarding(); };
  await listen('extension-seen', applyStatus);
  if (!deps.getSettings()?.onboarding_done) openOnboarding();
}
