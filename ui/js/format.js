const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];

export function bytes(n) {
  if (n == null) return '—';
  let i = 0;
  let v = n;
  while (v >= 1024 && i < UNITS.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i === 0 ? 0 : v < 10 ? 2 : 1)} ${UNITS[i]}`;
}

export const speed = (n) => (n > 0 ? `${bytes(n)}/s` : '');

export function eta(sec) {
  if (sec == null || !isFinite(sec)) return '';
  if (sec < 60) return `${sec}s`;
  const m = Math.floor(sec / 60), s = sec % 60;
  if (m < 60) return `${m}m ${s}s`;
  const h = Math.floor(m / 60);
  if (h < 48) return `${h}h ${m % 60}m`;
  return `${Math.floor(h / 24)}d ${h % 24}h`;
}

const dateFmt = new Intl.DateTimeFormat(undefined, { dateStyle: 'short', timeStyle: 'short' });
export const date = (ms) => (ms ? dateFmt.format(new Date(ms)) : '');

/**
 * Render a small Markdown subset (headings, bullets, **bold**) as DOM nodes.
 * Text only goes through textContent, so notes from the network cannot inject markup.
 */
export function renderNotes(el, md) {
  el.replaceChildren();
  let list = null;
  const inline = (parent, text) => {
    text.split(/(\*\*[^*]+\*\*)/).forEach((part) => {
      if (!part) return;
      const bold = /^\*\*(.+)\*\*$/.exec(part);
      parent.append(bold ? Object.assign(document.createElement('strong'), { textContent: bold[1] }) : part);
    });
    return parent;
  };
  for (const raw of (md || '').split('\n')) {
    const line = raw.trim();
    if (line.startsWith('<!--')) continue;
    const bullet = /^[-*]\s+(.*)/.exec(line);
    if (bullet) {
      list ??= el.appendChild(document.createElement('ul'));
      list.append(inline(document.createElement('li'), bullet[1]));
      continue;
    }
    list = null;
    if (!line) continue;
    const head = /^#{1,6}\s+(.*)/.exec(line);
    el.append(inline(document.createElement(head ? 'h4' : 'p'), head ? head[1] : line));
  }
}

export const STATUS_LABEL = {
  queued: 'Queued', connecting: 'Connecting', downloading: 'Downloading',
  paused: 'Paused', completed: 'Completed', failed: 'Failed',
};

export const CATEGORY_ICON = {
  Video: 'i-video', Music: 'i-music', Documents: 'i-doc', Compressed: 'i-zip',
  Programs: 'i-app', Images: 'i-image', Other: 'i-file',
};
