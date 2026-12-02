/* Galleria Expressive — site interaction */
(() => {
  const root = document.documentElement;
  const themeMeta = document.querySelector('meta[name="theme-color"]');

  /* ── theme ─────────────────────────────────────────────────── */
  const stored = localStorage.getItem('galleria-theme');
  if (stored === 'light' || stored === 'dark') {
    root.dataset.theme = stored;
  }
  const syncThemeMeta = () => {
    if (!themeMeta) return;
    themeMeta.setAttribute(
      'content',
      root.dataset.theme === 'dark' ? '#120f17' : '#f4ebe6'
    );
  };
  syncThemeMeta();

  document.querySelectorAll('[data-theme-toggle]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const next = root.dataset.theme === 'dark' ? 'light' : 'dark';
      root.dataset.theme = next;
      localStorage.setItem('galleria-theme', next);
      syncThemeMeta();
    });
  });

  /* ── nav elevation on scroll ───────────────────────────────── */
  const nav = document.querySelector('.nav');
  let ticking = false;
  const onScroll = () => {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(() => {
      if (nav) nav.classList.toggle('scrolled', window.scrollY > 24);
      ticking = false;
    });
  };
  window.addEventListener('scroll', onScroll, { passive: true });
  onScroll();

  /* ── reveal on scroll ──────────────────────────────────────── */
  const reveals = document.querySelectorAll('.reveal');
  if ('IntersectionObserver' in window) {
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add('in');
            io.unobserve(entry.target);
          }
        });
      },
      { rootMargin: '0px 0px -8% 0px', threshold: 0.08 }
    );
    reveals.forEach((el) => io.observe(el));
  } else {
    reveals.forEach((el) => el.classList.add('in'));
  }

  /* ── year ──────────────────────────────────────────────────── */
  document.querySelectorAll('[data-year]').forEach((el) => {
    el.textContent = String(new Date().getFullYear());
  });
})();
