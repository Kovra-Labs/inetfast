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

export const STATUS_LABEL = {
  queued: 'Queued', connecting: 'Connecting', downloading: 'Downloading',
  paused: 'Paused', completed: 'Completed', failed: 'Failed',
};

export const CATEGORY_ICON = {
  Video: 'i-video', Music: 'i-music', Documents: 'i-doc', Compressed: 'i-zip',
  Programs: 'i-app', Images: 'i-image', Other: 'i-file',
};
