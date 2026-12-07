// UI translations. The English text is the key; missing entries fall back to English.
// Static markup is translated by walking the DOM: text nodes, a few attributes, and
// elements marked [data-i18n-html] (their whole inner HTML, trusted static strings only).

const ID = {
  // Toolbar & sidebar
  'iNetFast logo': 'Logo iNetFast',
  'Download actions': 'Aksi unduhan',
  'Add URL (Ctrl+N)': 'Tambah URL (Ctrl+N)',
  'Add URL': 'Tambah URL',
  Resume: 'Lanjutkan',
  Pause: 'Jeda',
  Restart: 'Ulangi',
  'Delete (Del)': 'Hapus (Del)',
  Delete: 'Hapus',
  'Resume all': 'Lanjutkan semua',
  'Pause all': 'Jeda semua',
  All: 'Semua',
  'Remove completed from list': 'Hapus yang selesai dari daftar',
  Clear: 'Bersihkan',
  'Search downloads': 'Cari unduhan',
  'Toggle dark mode': 'Ganti mode gelap',
  Settings: 'Pengaturan',
  Filters: 'Filter',
  Status: 'Status',
  Downloading: 'Mengunduh',
  Unfinished: 'Belum selesai',
  Completed: 'Selesai',
  Categories: 'Kategori',
  Video: 'Video',
  Music: 'Musik',
  Documents: 'Dokumen',
  Compressed: 'Arsip',
  Programs: 'Program',
  Images: 'Gambar',
  Other: 'Lainnya',

  // Table & empty state
  Downloads: 'Unduhan',
  Name: 'Nama',
  Size: 'Ukuran',
  Progress: 'Progres',
  Speed: 'Kecepatan',
  'Time left': 'Sisa waktu',
  Added: 'Ditambahkan',
  'No downloads yet': 'Belum ada unduhan',
  'Click <strong>Add URL</strong>, paste a link (Ctrl+V), or download from your browser with the iNetFast extension.':
    'Klik <strong>Tambah URL</strong>, tempel link (Ctrl+V), atau unduh dari browser dengan extension iNetFast.',
  '{n} active': '{n} aktif',

  // Context menu
  Open: 'Buka',
  'Show in folder': 'Tampilkan di folder',
  'Copy URL': 'Salin URL',
  'Remove from list': 'Hapus dari daftar',
  'Delete with file': 'Hapus beserta file',

  // Add dialog
  'Add download': 'Tambah unduhan',
  Close: 'Tutup',
  'URL(s) — one per line': 'URL — satu per baris',
  'File name (optional)': 'Nama file (opsional)',
  'Detected automatically': 'Terdeteksi otomatis',
  'Save to': 'Simpan ke',
  'Default folder (by category)': 'Folder bawaan (per kategori)',
  Browse: 'Pilih',
  Connections: 'Koneksi',
  Default: 'Bawaan',
  'Start immediately': 'Langsung mulai',
  Cancel: 'Batal',
  Download: 'Unduh',
  'Checking server…': 'Memeriksa server…',
  'Size: {size} — checking server…': 'Ukuran: {size} — memeriksa server…',
  'Unknown name': 'Nama tidak diketahui',
  'Resume supported, multi-connection': 'Bisa dilanjutkan, multi-koneksi',
  'No resume support (single connection)': 'Tidak bisa dilanjutkan (satu koneksi)',
  'Could not reach server: {error}': 'Server tidak bisa dihubungi: {error}',
  'Not a valid http(s) URL: {url}': 'Bukan URL http(s) yang valid: {url}',
  'Enter at least one URL.': 'Masukkan minimal satu URL.',

  // Delete dialog
  'Delete downloads': 'Hapus unduhan',
  'Also delete downloaded files from disk': 'Hapus juga file yang sudah diunduh dari disk',
  'Delete "{name}" from the list?': 'Hapus "{name}" dari daftar?',
  'Delete {n} downloads from the list?': 'Hapus {n} unduhan dari daftar?',

  // Updates & changelog
  'Update available': 'Pembaruan tersedia',
  "What's new": 'Yang baru',
  Later: 'Nanti',
  'Install & restart': 'Pasang & mulai ulang',
  'iNetFast {version} is available (you have {current}).': 'iNetFast {version} tersedia (versi Anda {current}).',
  'You have the latest version.': 'Anda sudah memakai versi terbaru.',
  "What's new in iNetFast {version}": 'Yang baru di iNetFast {version}',
  Changelog: 'Catatan perubahan',
  'Checking…': 'Memeriksa…',
  'Check for updates automatically (at start-up and every 6 hours)': 'Periksa pembaruan otomatis (saat dibuka dan setiap 6 jam)',
  'Check now': 'Periksa sekarang',

  // Settings
  'Settings sections': 'Bagian pengaturan',
  General: 'Umum',
  Connection: 'Koneksi',
  Browser: 'Browser',
  Updates: 'Pembaruan',
  About: 'Tentang',
  Appearance: 'Tampilan',
  Theme: 'Tema',
  'Follow system': 'Ikuti sistem',
  Light: 'Terang',
  Dark: 'Gelap',
  Language: 'Bahasa',
  Behaviour: 'Perilaku',
  'Start iNetFast when I log in': 'Jalankan iNetFast saat saya login',
  'Start minimized to tray': 'Mulai dalam keadaan diperkecil ke tray',
  'Closing the window keeps iNetFast running in the tray': 'Menutup jendela tetap menjalankan iNetFast di tray',
  'Show a notification when a download finishes or fails': 'Tampilkan notifikasi saat unduhan selesai atau gagal',
  'Resume unfinished downloads on start': 'Lanjutkan unduhan yang belum selesai saat dibuka',
  'Default download folder': 'Folder unduhan bawaan',
  'Sort into category sub-folders (Video, Music, Documents…)': 'Pisahkan ke sub-folder kategori (Video, Musik, Dokumen…)',
  'Simultaneous downloads': 'Unduhan bersamaan',
  'Connections per download': 'Koneksi per unduhan',
  'If the file already exists': 'Jika file sudah ada',
  'Save with a new name': 'Simpan dengan nama baru',
  Overwrite: 'Timpa',
  'Speed limit (KiB/s, 0 = unlimited)': 'Batas kecepatan (KiB/s, 0 = tanpa batas)',
  'Connect timeout (s)': 'Batas waktu koneksi (detik)',
  'Read timeout (s)': 'Batas waktu baca (detik)',
  'Retries per connection (0 = forever)': 'Coba ulang per koneksi (0 = terus)',
  'Retry delay (s)': 'Jeda coba ulang (detik)',
  Proxy: 'Proxy',
  Mode: 'Mode',
  'System (environment)': 'Sistem (environment)',
  'No proxy': 'Tanpa proxy',
  Custom: 'Khusus',
  'Proxy URL': 'URL proxy',
  'http://host:8080 or socks5h://host:1080': 'http://host:8080 atau socks5h://host:1080',
  'User agent': 'User agent',
  'Take over downloads from the browser (they start in iNetFast automatically)': 'Ambil alih unduhan dari browser (langsung berjalan di iNetFast)',
  'Ask before downloading (show the add dialog first)': 'Tanya sebelum mengunduh (tampilkan dialog tambah dulu)',
  'Watch the clipboard: a copied download link opens the add dialog (works without the extension)':
    'Pantau clipboard: link unduhan yang disalin membuka dialog tambah (tanpa perlu extension)',
  'File types to capture (space separated)': 'Jenis file yang diambil alih (pisahkan dengan spasi)',
  'Minimum size to capture (KiB)': 'Ukuran minimum yang diambil alih (KiB)',
  'Extra Chromium extension IDs (one per line, optional)': 'ID extension Chromium tambahan (satu per baris, opsional)',
  'Browser connection': 'Koneksi browser',
  'Register with browsers': 'Daftarkan ke browser',
  Unregister: 'Batalkan pendaftaran',
  'Extension folder': 'Folder extension',
  'Browser setup guide': 'Panduan pemasangan browser',
  'Step-by-step instructions for each browser are in the <strong>Browser setup guide</strong>.':
    'Langkah-langkah untuk setiap browser ada di <strong>Panduan pemasangan browser</strong>.',
  Connected: 'Terhubung',
  'Not registered': 'Belum terdaftar',
  'No supported browser profile found.': 'Tidak ada profil browser yang didukung.',
  'Browsers registered': 'Browser berhasil didaftarkan',
  'Free and open source download manager (MIT License).': 'Pengelola unduhan gratis dan open source (Lisensi MIT).',
  'Settings folder:': 'Folder pengaturan:',
  'Reset all settings': 'Atur ulang semua pengaturan',
  'Reset all settings to their defaults?': 'Kembalikan semua pengaturan ke bawaan?',
  'Settings saved': 'Pengaturan disimpan',
  'Settings reset': 'Pengaturan diatur ulang',
  Save: 'Simpan',

  // Onboarding
  'Connect iNetFast to your browsers': 'Hubungkan iNetFast ke browser Anda',
  '<strong>Check the extension in every browser you use.</strong> iNetFast can only take over downloads in a browser that has the iNetFast extension installed and switched on. A browser without it keeps downloading files by itself.':
    '<strong>Periksa extension di setiap browser yang Anda pakai.</strong> iNetFast hanya bisa mengambil alih unduhan di browser yang sudah memasang dan mengaktifkan extension iNetFast. Browser tanpa extension tetap mengunduh file sendiri.',
  'No extension? Watch the clipboard: copying a download link opens the add dialog.':
    'Tidak pakai extension? Pantau clipboard: menyalin link unduhan membuka dialog tambah.',
  'Remind me later': 'Ingatkan nanti',
  Done: 'Selesai',
  'Open <code class="onb-url"></code> in the address bar': 'Buka <code class="onb-url"></code> di address bar',
  Copy: 'Salin',
  'Turn on <strong>Developer mode</strong> (switch at the top right; in Edge it is in the left sidebar; in Opera it is at the top).':
    'Aktifkan <strong>Developer mode</strong> (tombol di kanan atas; di Edge ada di sidebar kiri; di Opera ada di bagian atas).',
  'Click <strong>Load unpacked</strong> and select this folder:': 'Klik <strong>Load unpacked</strong> lalu pilih folder ini:',
  'Open folder': 'Buka folder',
  'Copy path': 'Salin path',
  'Make sure <strong>iNetFast Integration</strong> is switched on, then download any file to test it.':
    'Pastikan <strong>iNetFast Integration</strong> aktif, lalu unduh file apa saja untuk mencobanya.',
  'Keep the folder where it is: the browser loads the extension from it every time it starts.':
    'Jangan pindahkan folder ini: browser memuat extension dari sini setiap kali dibuka.',
  'Open the iNetFast page on Firefox Add-ons': 'Buka halaman iNetFast di Firefox Add-ons',
  'Open Firefox Add-ons': 'Buka Firefox Add-ons',
  'Click <strong>Add to Firefox</strong>, then <strong>Add</strong> to confirm.':
    'Klik <strong>Add to Firefox</strong>, lalu <strong>Add</strong> untuk konfirmasi.',
  'Download any file to test it.': 'Unduh file apa saja untuk mencobanya.',
  'Extension connected': 'Extension terhubung',
  'Not detected yet': 'Belum terdeteksi',
  'Extension folder not found': 'Folder extension tidak ditemukan',
  Copied: 'Disalin',
  'Could not copy': 'Gagal menyalin',

  // Download status & misc
  Queued: 'Antre',
  Connecting: 'Menghubungkan',
  Paused: 'Dijeda',
  Failed: 'Gagal',
  'URL copied': 'URL disalin',
  'Downloading from browser: {name}': 'Mengunduh dari browser: {name}',
  '{n} connection(s)': '{n} koneksi',
  'Error: {error}': 'Galat: {error}',
  'Something went wrong': 'Terjadi kesalahan',
};

const DICTS = { id: ID };
let lang = 'en';
const ATTRS = ['title', 'placeholder', 'aria-label', 'alt'];
const norm = (s) => s.replace(/\s+/g, ' ').trim();

export const getLanguage = () => lang;

/** Translate an English string; `{name}` placeholders are filled from vars. */
export function t(en, vars) {
  let s = DICTS[lang]?.[en] ?? en;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  return s;
}

/** Translate static markup under root (call again after a language change). */
export function translateTree(root = document.body) {
  for (const el of root.querySelectorAll('[data-i18n-html]')) {
    el.dataset.i18nHtml ||= norm(el.innerHTML);
    el.innerHTML = t(el.dataset.i18nHtml);
  }
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => (n.parentElement.closest('[data-i18n-html], script, style, svg, code, #rows')
      ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
  });
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    n.i18nKey ??= norm(n.nodeValue);
    if (!n.i18nKey || !(n.i18nKey in ID)) continue;
    const pad = n.nodeValue.match(/^\s*/)[0];
    n.nodeValue = pad + t(n.i18nKey);
  }
  for (const a of ATTRS) {
    for (const el of root.querySelectorAll(`[${a}]`)) {
      if (el.closest('#rows')) continue;
      const store = `i18n${a.replace(/(^|-)(\w)/g, (_, __, c) => c.toUpperCase())}`;
      el.dataset[store] ??= el.getAttribute(a);
      el.setAttribute(a, t(el.dataset[store]));
    }
  }
}

export function setLanguage(next) {
  lang = DICTS[next] ? next : 'en';
  document.documentElement.lang = lang;
  translateTree();
}
