// Thin wrapper around the Tauri IPC (exposed via withGlobalTauri).
const T = window.__TAURI__;

export const invoke = (cmd, args) => T.core.invoke(cmd, args);
export const listen = (event, cb) => T.event.listen(event, (e) => cb(e.payload));
export const pickFolder = async (defaultPath) => {
  const res = await T.dialog.open({ directory: true, multiple: false, defaultPath: defaultPath || undefined });
  return typeof res === 'string' ? res : null;
};

export const api = {
  list: () => invoke('list_downloads'),
  add: (items) => invoke('add_downloads', { items }),
  probe: (url, pendingId) => invoke('probe_url', { url, pendingId: pendingId || null }),
  discardPending: (pendingId) => invoke('discard_pending', { pendingId }),
  pause: (ids) => invoke('pause', { ids }),
  resume: (ids) => invoke('resume', { ids }),
  pauseAll: () => invoke('pause_all'),
  resumeAll: () => invoke('resume_all'),
  remove: (ids, deleteFile) => invoke('remove', { ids, deleteFile }),
  restart: (id) => invoke('restart', { id }),
  clearCompleted: () => invoke('clear_completed'),
  openFile: (id) => invoke('open_file', { id }),
  showInFolder: (id) => invoke('show_in_folder', { id }),
  getSettings: () => invoke('get_settings'),
  saveSettings: (settings) => invoke('save_settings', { settings }),
  resetSettings: () => invoke('reset_settings'),
  browserStatus: () => invoke('browser_status'),
  registerBrowsers: () => invoke('register_browsers'),
  unregisterBrowsers: () => invoke('unregister_browsers'),
  appInfo: () => invoke('app_info'),
  openExtensionDir: () => invoke('open_extension_dir'),
  extensionStatus: () => invoke('extension_status'),
  openFirefoxAddon: () => invoke('open_firefox_addon'),
  finishOnboarding: () => invoke('finish_onboarding'),
  changelog: () => invoke('changelog'),
  whatsNew: () => invoke('whats_new'),
  checkUpdate: () => invoke('check_update'),
  installUpdate: () => invoke('install_update'),
};
