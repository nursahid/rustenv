/* Local embedded Toastr notification engine (zero external dependencies) */
window.toastr = (function () {
  function show(type, message, title) {
    let box = document.getElementById('toast-container');
    if (!box) {
      box = document.createElement('div');
      box.id = 'toast-container';
      document.body.appendChild(box);
    }
    const el = document.createElement('div');
    el.className = 'toast toast-' + type;
    el.innerHTML = (title ? '<div class="toast-title">' + title + '</div>' : '') + '<div>' + message + '</div>';
    el.onclick = () => el.remove();
    box.appendChild(el);
    setTimeout(() => { if (el.parentNode) el.remove(); }, 4000);
  }
  return {
    success: (m, t) => show('success', m, t || 'Success'),
    info: (m, t) => show('info', m, t || 'Info'),
    warning: (m, t) => show('warning', m, t || 'Warning'),
    error: (m, t) => show('error', m, t || 'Error')
  };
})();
