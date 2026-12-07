import { api, listen, pickFolder } from './api.js';
import * as fmt from './format.js';
import { initSettings, openSettings, getSettings, saveSettings, applyTheme, toggleTheme } from './settings.js';
import { initOnboarding } from './onboarding.js';
import { t, setLanguage } from './i18n.js';

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];

const state = {
  items: new Map(),   // id -> record
  live: new Map(),    // id -> { speed, eta, connections }
  rows: new Map(),    // id -> <tr>
  selected: new Set(),
  anchor: null,
  filter: 'all',
  search: '',
  sort: { key: 'created_at', asc: false },
};

const ACTIVE = new Set(['queued', 'connecting', 'downloading']);

// ---------- helpers ----------
export function toast(msg, kind = '') {
  const el = document.createElement('div');
  el.className = `toast ${kind}`;
  el.textContent = msg;
  $('#toasts').append(el);
  setTimeout(() => el.remove(), kind === 'error' ? 6000 : 3500);
}

const errMsg = (e) => (typeof e === 'string' ? e : e?.message || t('Something went wrong'));

async function run(fn) {
  try { return await fn(); } catch (e) { toast(errMsg(e), 'error'); return undefined; }
}

function icon(id) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  use.setAttribute('href', `#${id}`);
  svg.append(use);
  return svg;
}

// ---------- filtering / sorting ----------
function matches(r) {
  const f = state.filter;
  if (f === 'active' && !ACTIVE.has(r.status)) return false;
  if (f === 'completed' && r.status !== 'completed') return false;
  if (f === 'unfinished' && r.status === 'completed') return false;
  if (f.startsWith('cat:') && r.category !== f.slice(4)) return false;
  if (state.search && !r.file_name.toLowerCase().includes(state.search) && !r.url.toLowerCase().includes(state.search)) return false;
  return true;
}

function sortValue(r, key) {
  if (key === 'progress') return r.total_size ? r.downloaded / r.total_size : 0;
  if (key === 'file_name') return r.file_name.toLowerCase();
  return r[key] ?? 0;
}

function visible() {
  const { key, asc } = state.sort;
  return [...state.items.values()].filter(matches).sort((a, b) => {
    const x = sortValue(a, key), y = sortValue(b, key);
    return (x < y ? -1 : x > y ? 1 : 0) * (asc ? 1 : -1);
  });
}

// ---------- rendering ----------
function makeRow(id) {
  const tr = document.createElement('tr');
  tr.dataset.id = id;
  tr.innerHTML = '<td class="c-name"><div class="name-cell"><span></span></div></td>'
    + '<td class="c-size"></td>'
    + '<td class="c-progress"><div class="progress-cell"><div class="bar"><i></i></div><small></small></div></td>'
    + '<td class="c-speed"></td><td class="c-eta"></td>'
    + '<td class="c-status"><span class="status"></span></td><td class="c-date"></td>';
  state.rows.set(id, tr);
  return tr;
}

function updateRow(tr, r) {
  const live = state.live.get(r.id) || {};
  const cells = tr.children;
  const nameCell = cells[0].firstChild;
  const iconId = fmt.CATEGORY_ICON[r.category] || 'i-file';
  if (nameCell.dataset.icon !== iconId) {
    nameCell.querySelector('svg')?.remove();
    nameCell.prepend(icon(iconId));
    nameCell.dataset.icon = iconId;
  }
  nameCell.lastChild.textContent = r.file_name;
  cells[0].title = `${r.file_name}\n${r.url}${r.error ? `\n\n${t('Error: {error}', { error: r.error })}` : ''}`;
  cells[1].textContent = fmt.bytes(r.total_size);

  const bar = cells[2].querySelector('.bar');
  const pct = r.total_size ? Math.min(100, (r.downloaded / r.total_size) * 100) : r.status === 'completed' ? 100 : 0;
  bar.className = `bar ${r.status === 'completed' ? 'done' : r.status === 'failed' ? 'failed' : r.status === 'paused' ? 'paused' : ''}`;
  if (!r.total_size && r.status === 'downloading') bar.classList.add('indeterminate');
  bar.firstChild.style.width = `${pct}%`;
  cells[2].querySelector('small').textContent = r.total_size ? `${Math.floor(pct)}%` : r.downloaded ? fmt.bytes(r.downloaded) : '';

  const running = r.status === 'downloading';
  cells[3].textContent = running ? fmt.speed(live.speed) : '';
  cells[3].title = running && live.connections ? t('{n} connection(s)', { n: live.connections }) : '';
  cells[4].textContent = running ? fmt.eta(live.eta) : '';
  const st = cells[5].firstChild;
  st.className = `status ${r.status}`;
  st.textContent = t(fmt.STATUS_LABEL[r.status] || r.status);
  cells[6].textContent = fmt.date(r.completed_at || r.created_at);
  tr.classList.toggle('selected', state.selected.has(r.id));
}

let renderQueued = false;
function render() {
  if (renderQueued) return;
  renderQueued = true;
  requestAnimationFrame(() => {
    renderQueued = false;
    const list = visible();
    const body = $('#rows');
    const frag = document.createDocumentFragment();
    for (const r of list) {
      const tr = state.rows.get(r.id) || makeRow(r.id);
      updateRow(tr, r);
      frag.append(tr);
    }
    body.replaceChildren(frag);
    $('#empty').hidden = list.length > 0;
    updateCounts();
    updateToolbar();
    updateStatusbar();
  });
}

function updateCounts() {
  const counts = { all: 0, active: 0, unfinished: 0, completed: 0 };
  for (const r of state.items.values()) {
    counts.all++;
    if (ACTIVE.has(r.status)) counts.active++;
    if (r.status === 'completed') counts.completed++; else counts.unfinished++;
    counts[`cat:${r.category}`] = (counts[`cat:${r.category}`] || 0) + 1;
  }
  for (const el of $$('[data-count]')) el.textContent = counts[el.dataset.count] || '';
}

function selectedRecords() {
  return [...state.selected].map((id) => state.items.get(id)).filter(Boolean);
}

function updateToolbar() {
  const sel = selectedRecords();
  $('#btn-resume').disabled = !sel.some((r) => r.status === 'paused' || r.status === 'failed');
  $('#btn-pause').disabled = !sel.some((r) => ACTIVE.has(r.status));
  $('#btn-restart').disabled = sel.length !== 1;
  $('#btn-delete').disabled = sel.length === 0;
}

function updateStatusbar() {
  let total = 0, active = 0;
  for (const [id, l] of state.live) {
    if (state.items.get(id)?.status === 'downloading') { total += l.speed || 0; active++; }
  }
  $('#sb-speed').textContent = `↓ ${fmt.speed(total) || '0 B/s'}`;
  $('#sb-active').textContent = t('{n} active', { n: active });
}

// ---------- selection & context menu ----------
function select(id, e) {
  const ids = visible().map((r) => r.id);
  if (e?.shiftKey && state.anchor && ids.includes(state.anchor)) {
    const [a, b] = [ids.indexOf(state.anchor), ids.indexOf(id)].sort((x, y) => x - y);
    if (!(e.ctrlKey || e.metaKey)) state.selected.clear();
    ids.slice(a, b + 1).forEach((x) => state.selected.add(x));
  } else if (e?.ctrlKey || e?.metaKey) {
    state.selected.has(id) ? state.selected.delete(id) : state.selected.add(id);
    state.anchor = id;
  } else {
    state.selected = new Set([id]);
    state.anchor = id;
  }
  for (const [rid, tr] of state.rows) tr.classList.toggle('selected', state.selected.has(rid));
  updateToolbar();
}

function showMenu(x, y) {
  const menu = $('#ctx');
  const sel = selectedRecords();
  const one = sel.length === 1 ? sel[0] : null;
  const can = {
    open: one?.status === 'completed',
    folder: !!one,
    resume: sel.some((r) => r.status === 'paused' || r.status === 'failed'),
    pause: sel.some((r) => ACTIVE.has(r.status)),
    restart: !!one,
    copy: sel.length > 0,
    remove: sel.length > 0,
    delete: sel.length > 0,
  };
  for (const b of $$('button', menu)) b.disabled = !can[b.dataset.act];
  menu.hidden = false;
  const { innerWidth: w, innerHeight: h } = window;
  const r = menu.getBoundingClientRect();
  menu.style.left = `${Math.min(x, w - r.width - 4)}px`;
  menu.style.top = `${Math.min(y, h - r.height - 4)}px`;
  menu.querySelector('button:not(:disabled)')?.focus();
}
const hideMenu = () => { $('#ctx').hidden = true; };

async function copyText(text) {
  try { await navigator.clipboard.writeText(text); }
  catch {
    const ta = Object.assign(document.createElement('textarea'), { value: text });
    document.body.append(ta); ta.select(); document.execCommand('copy'); ta.remove();
  }
  toast(t('URL copied'));
}

async function doAction(act) {
  const sel = selectedRecords();
  const ids = sel.map((r) => r.id);
  if (!ids.length && !['resume-all', 'pause-all'].includes(act)) return;
  switch (act) {
    case 'open': return run(() => api.openFile(ids[0]));
    case 'folder': return run(() => api.showInFolder(ids[0]));
    case 'resume': return run(() => api.resume(ids));
    case 'pause': return run(() => api.pause(ids));
    case 'restart': return run(() => api.restart(ids[0]));
    case 'copy': return copyText(sel.map((r) => r.url).join('\n'));
    case 'remove': return run(() => api.remove(ids, false));
    case 'delete': return openDelete(true);
  }
}

// ---------- delete dialog ----------
function openDelete(withFile = false) {
  const n = state.selected.size;
  if (!n) return;
  $('#del-text').textContent = n === 1
    ? t('Delete "{name}" from the list?', { name: selectedRecords()[0].file_name })
    : t('Delete {n} downloads from the list?', { n });
  $('#del-file').checked = withFile;
  $('#dlg-delete').showModal();
}

// ---------- add dialog ----------
let pendingId = null;
let probeSeq = 0;

function openAdd({ url = '', filename = '', pending = null, size = null } = {}) {
  if (pendingId && pendingId !== pending) api.discardPending(pendingId).catch(() => {});
  pendingId = pending;
  $('#add-urls').value = url;
  $('#add-name').value = filename || '';
  $('#add-dir').value = '';
  $('#add-conns').value = '0';
  $('#add-start').checked = true;
  $('#add-error').hidden = true;
  $('#add-probe').hidden = true;
  const dlg = $('#dlg-add');
  if (!dlg.open) dlg.showModal();
  (url ? $('#add-submit') : $('#add-urls')).focus();
  if (url) probe(size);
}

function parseUrls() {
  return $('#add-urls').value.split(/\s+/).map((s) => s.trim()).filter(Boolean);
}

async function probe(knownSize) {
  const urls = parseUrls();
  $('#add-name-field').hidden = urls.length > 1;
  const box = $('#add-probe');
  if (urls.length !== 1 || !/^https?:\/\//i.test(urls[0])) { box.hidden = true; return; }
  const seq = ++probeSeq;
  box.hidden = false;
  box.textContent = knownSize ? t('Size: {size} — checking server…', { size: fmt.bytes(knownSize) }) : t('Checking server…');
  try {
    const info = await api.probe(urls[0], pendingId);
    if (seq !== probeSeq) return;
    box.textContent = `${info.file_name || t('Unknown name')} · ${fmt.bytes(info.total_size)} · ${t(info.resumable ? 'Resume supported, multi-connection' : 'No resume support (single connection)')}`;
    if (!$('#add-name').value && info.file_name) $('#add-name').placeholder = info.file_name;
  } catch (e) {
    if (seq === probeSeq) box.textContent = t('Could not reach server: {error}', { error: errMsg(e) });
  }
}

async function submitAdd(e) {
  e.preventDefault();
  const urls = parseUrls();
  const err = $('#add-error');
  const bad = urls.find((u) => !/^https?:\/\/\S+$/i.test(u));
  if (!urls.length || bad) {
    err.textContent = bad ? t('Not a valid http(s) URL: {url}', { url: bad }) : t('Enter at least one URL.');
    err.hidden = false;
    return;
  }
  const single = urls.length === 1;
  const items = urls.map((url) => ({
    url,
    fileName: single ? $('#add-name').value.trim() || null : null,
    saveDir: $('#add-dir').value.trim() || null,
    connections: Number($('#add-conns').value) || null,
    start: $('#add-start').checked,
    pendingId: single ? pendingId : null,
  }));
  try {
    await api.add(items);
    pendingId = null;
    $('#dlg-add').close();
  } catch (ex) {
    err.textContent = errMsg(ex);
    err.hidden = false;
  }
}

// ---------- updates ----------
// Release notes hold English first, then Indonesian after this marker.
const ID_MARKER = '<!-- lang:id -->';
function localNotes(notes) {
  if (!notes) return '';
  const [en, id] = notes.split(ID_MARKER);
  return (getSettings()?.language === 'id' && id ? id : en).trim();
}

function showUpdate(u) {
  if ($('#dlg-update').open) return;
  const notes = localNotes(u.notes);
  $('#upd-text').textContent = t('iNetFast {version} is available (you have {current}).', { version: u.version, current: u.current });
  fmt.renderNotes($('#upd-notes'), notes);
  $('#upd-notes').hidden = $('#upd-notes-title').hidden = !notes;
  $('#upd-bar').hidden = true;
  $('#upd-install').disabled = false;
  $('#dlg-update').showModal();
}

function showNotes(title, text) {
  $('#cl-title').textContent = title;
  fmt.renderNotes($('#cl-text'), text);
  $('#dlg-changelog').showModal();
}

export async function showChangelog() {
  try { showNotes(t('Changelog'), await api.changelog()); } catch (e) { toast(errMsg(e), 'error'); }
}

export async function checkForUpdates(silent) {
  try {
    const u = await api.checkUpdate();
    if (!u) { if (!silent) toast(t('You have the latest version.'), 'success'); return false; }
    showUpdate(u);
    return true;
  } catch (e) {
    if (!silent) toast(errMsg(e), 'error');
    return false;
  }
}

// ---------- events ----------
function bindUi() {
  $('#btn-add').onclick = () => openAdd();
  $('#btn-resume').onclick = () => doAction('resume');
  $('#btn-pause').onclick = () => doAction('pause');
  $('#btn-restart').onclick = () => doAction('restart');
  $('#btn-delete').onclick = () => openDelete(false);
  $('#btn-resume-all').onclick = () => run(api.resumeAll);
  $('#btn-pause-all').onclick = () => run(api.pauseAll);
  $('#btn-clear').onclick = () => run(api.clearCompleted);
  $('#btn-settings').onclick = () => openSettings();
  $('#btn-theme').onclick = () => toggleTheme();

  $('#search').oninput = (e) => { state.search = e.target.value.trim().toLowerCase(); render(); };

  for (const b of $$('.sidebar button')) {
    b.onclick = () => {
      $$('.sidebar button').forEach((x) => x.classList.toggle('active', x === b));
      state.filter = b.dataset.filter;
      render();
    };
  }
  for (const th of $$('th[data-sort]')) {
    th.onclick = () => {
      const key = th.dataset.sort;
      state.sort = { key, asc: state.sort.key === key ? !state.sort.asc : key === 'file_name' };
      $$('th[data-sort]').forEach((x) => x.classList.remove('sorted', 'asc'));
      th.classList.add('sorted');
      th.classList.toggle('asc', state.sort.asc);
      render();
    };
  }

  const rows = $('#rows');
  rows.addEventListener('mousedown', (e) => {
    const tr = e.target.closest('tr');
    if (!tr) return;
    if (e.button === 2 && state.selected.has(tr.dataset.id)) return;
    select(tr.dataset.id, e);
  });
  rows.addEventListener('dblclick', (e) => {
    const r = state.items.get(e.target.closest('tr')?.dataset.id);
    if (!r) return;
    if (r.status === 'completed') run(() => api.openFile(r.id));
    else if (ACTIVE.has(r.status)) run(() => api.pause([r.id]));
    else run(() => api.resume([r.id]));
  });
  $('#table-wrap').addEventListener('mousedown', (e) => {
    if (!e.target.closest('tr') && e.button === 0) { state.selected.clear(); render(); }
  });
  document.addEventListener('contextmenu', (e) => {
    if (e.target.closest('input, textarea')) return;
    e.preventDefault();
    if (e.target.closest('#rows tr')) showMenu(e.clientX, e.clientY);
  });
  document.addEventListener('mousedown', (e) => { if (!e.target.closest('#ctx')) hideMenu(); });
  $('#ctx').addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    hideMenu();
    doAction(b.dataset.act);
  });

  // Dialogs
  for (const d of $$('dialog')) {
    d.addEventListener('click', (e) => { if (e.target.closest('[data-close]')) d.close(); });
  }
  $('#dlg-add').addEventListener('close', () => {
    if (pendingId) { api.discardPending(pendingId).catch(() => {}); pendingId = null; }
  });
  $('#form-add').addEventListener('submit', submitAdd);
  let probeTimer;
  $('#add-urls').addEventListener('input', () => { clearTimeout(probeTimer); probeTimer = setTimeout(() => probe(), 500); });
  $('#add-browse').onclick = async () => {
    const dir = await pickFolder($('#add-dir').value || getSettings()?.engine.download_dir);
    if (dir) $('#add-dir').value = dir;
  };
  $('#dlg-delete form').addEventListener('submit', (e) => {
    e.preventDefault();
    const ids = [...state.selected];
    $('#dlg-delete').close();
    run(() => api.remove(ids, $('#del-file').checked));
  });
  $('#upd-install').onclick = async () => {
    $('#upd-install').disabled = true;
    $('#upd-bar').hidden = false;
    try { await api.installUpdate(); } catch (e) { toast(errMsg(e), 'error'); $('#upd-install').disabled = false; }
  };

  // Keyboard
  document.addEventListener('keydown', (e) => {
    if (e.target.closest('input, textarea, select, dialog')) return;
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); openAdd(); }
    else if (mod && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      state.selected = new Set(visible().map((r) => r.id));
      render();
    } else if (e.key === 'Delete') openDelete(e.shiftKey);
    else if (e.key === 'Enter' && state.selected.size === 1) doAction('open');
    else if (e.key === 'Escape') hideMenu();
  });
  // Paste a link anywhere to add it.
  document.addEventListener('paste', (e) => {
    if (e.target.closest('input, textarea') || $('dialog[open]')) return;
    const text = e.clipboardData?.getData('text')?.trim();
    if (text && /^https?:\/\//i.test(text)) openAdd({ url: text });
  });
}

async function bindBackend() {
  await listen('download-upsert', (r) => {
    state.items.set(r.id, r);
    if (r.status !== 'downloading') state.live.delete(r.id);
    render();
  });
  await listen('download-removed', (id) => {
    state.items.delete(id);
    state.live.delete(id);
    state.rows.delete(id);
    state.selected.delete(id);
    render();
  });
  await listen('download-progress', (list) => {
    for (const p of list) {
      const r = state.items.get(p.id);
      if (!r) continue;
      r.downloaded = p.downloaded;
      r.total_size = p.total_size;
      state.live.set(p.id, p);
      const tr = state.rows.get(p.id);
      if (tr?.isConnected) updateRow(tr, r);
    }
    updateStatusbar();
  });
  await listen('external-add', (p) => {
    // A copied link must not replace what the user is doing in another dialog.
    if (p.source === 'clipboard' && $('dialog[open]')) return;
    openAdd({ url: p.url, filename: p.filename, pending: p.pendingId, size: p.fileSize });
  });
  await listen('external-added', (name) => toast(t('Downloading from browser: {name}', { name }), 'success'));
  await listen('update-available', showUpdate);
  await listen('update-progress', ({ received, total }) => {
    const i = $('#upd-bar i');
    i.style.width = total ? `${Math.min(100, (received / total) * 100)}%` : '50%';
  });
  await listen('settings-changed', (s) => applyTheme(s.theme));
}

async function main() {
  bindUi();
  await bindBackend();
  const [list, info, initial] = await Promise.all([api.list(), api.appInfo(), api.getSettings()]);
  setLanguage(initial.language);
  list.forEach((r) => state.items.set(r.id, r));
  $('#sb-version').textContent = `v${info.version}`;
  render();
  await initSettings(info, { toast, checkForUpdates, showChangelog });
  // Updates are checked by the app in the background ("update-available").
  const news = await api.whatsNew().catch(() => null);
  if (news) showNotes(t("What's new in iNetFast {version}", { version: news.version }), news.notes);
  await initOnboarding(info, { toast, getSettings, saveSettings });
}

main().catch((e) => toast(errMsg(e), 'error'));
