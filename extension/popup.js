const ext = globalThis.browser ?? globalThis.chrome;
const $ = (id) => document.getElementById(id);

async function load() {
  const s = await ext.runtime.sendMessage({ type: 'status' });
  $('enabled').checked = s.enabled;
  $('status').textContent = s.available ? (s.capture ? 'Connected to iNetFast' : 'Connected (capture disabled in app)') : 'iNetFast app not found';
  $('status').className = `status ${s.available ? 'ok' : 'bad'}`;
  $('help').hidden = s.available;
}

$('enabled').addEventListener('change', (e) => ext.runtime.sendMessage({ type: 'toggle', enabled: e.target.checked }));
$('open').addEventListener('click', async () => {
  const r = await ext.runtime.sendMessage({ type: 'show' });
  if (r?.ok) window.close(); else { $('status').textContent = 'Could not start iNetFast'; $('status').className = 'status bad'; }
});
load();
