(() => {
  const root = document.querySelector('[data-demo]');
  if (!root) return;
  const buttons = [...root.querySelectorAll('[data-step]')];
  const panels = [...root.querySelectorAll('[data-panel]')];
  const play = root.querySelector('[data-play]');
  const progress = root.querySelector('[data-progress]');
  const meter = root.querySelector('.meter');
  const footer = root.querySelector('.demo-footer');
  if (buttons.length !== panels.length || buttons.length < 2) return;
  const digits = new Intl.NumberFormat(document.documentElement.lang === 'fa' ? 'fa-IR' : 'en');
  let active = 0;
  let timer = null;
  const stop = () => {
    if (timer !== null) clearInterval(timer);
    timer = null;
    play.textContent = play.dataset.textStart;
  };
  const show = (index, announce) => {
    active = index;
    buttons.forEach((button, i) => button.setAttribute('aria-pressed', String(i === index)));
    panels.forEach((panel, i) => {
      panel.hidden = i !== index;
      panel.classList.toggle('active', i === index);
    });
    progress.textContent = progress.dataset.format
      .replace('{i}', digits.format(index + 1)).replace('{n}', digits.format(buttons.length));
    meter.style.setProperty('--progress', (100 * (index + 1) / buttons.length) + '%');
    const status = root.querySelector('[data-status]');
    status.textContent = announce ? panels[index].querySelector('h3').textContent : '';
  };
  root.querySelector('.steps').hidden = false;
  footer.hidden = false;
  play.hidden = false;
  buttons.forEach((button, i) => button.addEventListener('click', () => { stop(); show(i, true); }));
  play.addEventListener('click', () => {
    if (timer !== null) return stop();
    show(0, true);
    play.textContent = play.dataset.textStop;
    timer = setInterval(() => {
      if (active >= buttons.length - 1) return stop();
      show(active + 1, true);
    }, 4200);
  });
  document.querySelectorAll('[data-preview-step]').forEach(link => link.addEventListener('click', () => {
    const index = Number(link.dataset.previewStep);
    if (!panels[index]) return;
    stop();
    show(index, true);
  }));
  document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); });
  if ('IntersectionObserver' in window) {
    const observer = new IntersectionObserver(([entry]) => { if (!entry.isIntersecting) stop(); });
    observer.observe(root);
  }
  const linked = panels.findIndex(panel => "#" + panel.id === location.hash);
  show(linked === -1 ? 0 : linked, false);
})();
