// iNetFast browser integration (Chromium + Firefox, Manifest V3).
const HOST = 'com.inetfast.host';
const PING_TTL = 60_000;
const ext = globalThis.browser ?? globalThis.chrome;

let config = { capture: true, extensions: [], minSize: 0 };
let available = false;
let lastPing = 0;

const native = (msg) => ext.runtime.sendNativeMessage(HOST, msg);

async function isEnabled() {
  const { enabled = true } = await ext.storage.local.get('enabled');
  return enabled;
}

async function refresh(force = false) {
  if (!force && Date.now() - lastPing < PING_TTL) return available;
  lastPing = Date.now();
  try {
    const r = await native({ type: 'ping' });
    available = !!r?.ok;
    if (r?.config) config = r.config;
  } catch {
    available = false;
  }
  await updateBadge();
  return available;
}

async function updateBadge() {
  const on = available && (await isEnabled());
  ext.action.setBadgeText({ text: on ? '' : 'off' });
  ext.action.setBadgeBackgroundColor?.({ color: '#64748b' });
}

const baseName = (p) => (p || '').split(/[\\/]/).pop();

function nameFromUrl(url) {
  try { return decodeURIComponent(new URL(url).pathname.split('/').filter(Boolean).pop() || ''); } catch { return ''; }
}

function extOf(name) {
  const m = /\.([a-z0-9]{1,16})$/i.exec(name || '');
  return m ? m[1].toLowerCase() : '';
}

async function cookiesFor(url) {
  try {
    const list = await ext.cookies.getAll({ url });
    return list.map((c) => `${c.name}=${c.value}`).join('; ') || undefined;
  } catch {
    return undefined;
  }
}

// Binary-looking MIME types, used when the file name has no known extension.
const BINARY_MIME = /^(video|audio)\/|^application\/(octet-stream|zip|gzip|x-(7z|rar|tar|xz|bzip2|gzip|zip|msdownload|msi|iso9660|apple-diskimage|debian-package|rpm|executable)|vnd\.(rar|android\.package-archive|debian\.binary-package)|pdf|epub)/i;

function typeAllowed(name, url, mime) {
  if (!config.extensions?.length) return true;
  const e = extOf(name) || extOf(nameFromUrl(url));
  if (e && config.extensions.includes(e)) return true;
  return !e && BINARY_MIME.test(mime || '');
}

function shouldCapture(item, name) {
  const url = item.finalUrl || item.url;
  if (!/^https?:/i.test(url)) return false; // blob:, data:, file: stay in the browser
  if (!config.capture) return false;
  if (!typeAllowed(name, url, item.mime)) return false;
  const size = item.totalBytes > 0 ? item.totalBytes : item.fileSize;
  if (config.minSize > 0 && size > 0 && size < config.minSize) return false;
  return true;
}

async function sendToApp({ url, filename, referrer, fileSize }) {
  const reply = await native({
    type: 'download',
    url,
    filename: filename || undefined,
    referrer: referrer || undefined,
    cookies: await cookiesFor(url),
    userAgent: navigator.userAgent,
    fileSize: fileSize > 0 ? fileSize : undefined,
  });
  if (!reply?.ok) throw new Error(reply?.error || 'iNetFast did not accept the download');
}

/** Try to hand the browser download to iNetFast; returns true when taken over. */
async function takeOver(item, name) {
  if (item.state && item.state !== 'in_progress') return false;
  if (!(await isEnabled()) || !(await refresh())) return false;
  if (!shouldCapture(item, name)) return false;
  try {
    await sendToApp({
      url: item.finalUrl || item.url,
      filename: name,
      referrer: item.referrer,
      fileSize: item.totalBytes > 0 ? item.totalBytes : item.fileSize,
    });
  } catch (e) {
    console.warn('iNetFast:', e);
    return false; // let the browser keep downloading
  }
  try {
    await ext.downloads.cancel(item.id);
    await ext.downloads.erase({ id: item.id });
  } catch { /* already finished or removed */ }
  return true;
}

if (ext.downloads.onDeterminingFilename) {
  // Chromium: the final file name (incl. Content-Disposition) is known here.
  ext.downloads.onDeterminingFilename.addListener((item, suggest) => {
    takeOver(item, baseName(item.filename)).then((taken) => { if (!taken) suggest(); });
    return true;
  });
} else {
  // Firefox
  ext.downloads.onCreated.addListener((item) => { takeOver(item, baseName(item.filename)); });
}

function createMenus() {
  ext.contextMenus.removeAll(() => {
    ext.contextMenus.create({ id: 'inetfast-link', title: 'Download with iNetFast', contexts: ['link', 'image', 'video', 'audio'] });
  });
}

ext.contextMenus.onClicked.addListener(async (info, tab) => {
  const url = info.linkUrl || info.srcUrl;
  if (!url || !/^https?:/i.test(url)) return;
  try {
    await sendToApp({ url, referrer: info.pageUrl || tab?.url });
  } catch (e) {
    console.warn('iNetFast:', e);
  }
});

ext.runtime.onInstalled.addListener(() => { createMenus(); refresh(true); });
ext.runtime.onStartup.addListener(() => { createMenus(); refresh(true); });

// Popup messages.
ext.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    if (msg?.type === 'status') {
      await refresh(true);
      sendResponse({ available, enabled: await isEnabled(), capture: config.capture });
    } else if (msg?.type === 'toggle') {
      await ext.storage.local.set({ enabled: !!msg.enabled });
      await updateBadge();
      sendResponse({ ok: true });
    } else if (msg?.type === 'show') {
      try { await native({ type: 'show' }); sendResponse({ ok: true }); } catch (e) { sendResponse({ ok: false, error: String(e) }); }
    }
  })();
  return true;
});
