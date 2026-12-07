// Apply the saved theme before first paint to avoid a flash.
(function () {
  var t = localStorage.getItem('inetfast-theme') || 'system';
  if (t === 'system') t = matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  document.documentElement.dataset.theme = t;
})();
