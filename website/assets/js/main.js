/* Galleria Expressive — site interaction */
(() => {
  const root = document.documentElement;
  const themeMeta = document.querySelector('meta[name="theme-color"]');

  /* ── storage (sandboxed previews can throw) ────────────────── */
  const readTheme = () => {
    try { return localStorage.getItem('galleria-theme'); } catch { return null; }
  };
  const saveTheme = (theme) => {
    try { localStorage.setItem('galleria-theme', theme); } catch { /* ignore */ }
  };

  /* ── theme ─────────────────────────────────────────────────── */
  const stored = readTheme();
  if (stored === 'light' || stored === 'dark') root.dataset.theme = stored;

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
      saveTheme(next);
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

  /* ── reveal on scroll ──────────────────────────────────────────
     The `.js` class is added here, not inline, so a script failure
     (blocked JS, sandboxed storage, CSP) leaves the content visible
     instead of permanently hidden. A timeout is the final safety net
     for preview panes where IntersectionObserver never fires.        */
  const reveals = Array.from(document.querySelectorAll('.reveal'));
  const revealAll = () => reveals.forEach((el) => el.classList.add('in'));

  if (reveals.length) {
    if ('IntersectionObserver' in window) {
      try {
        const io = new IntersectionObserver(
          (entries) => {
            entries.forEach((entry) => {
              if (entry.isIntersecting) {
                entry.target.classList.add('in');
                io.unobserve(entry.target);
              }
            });
          },
          { rootMargin: '0px 0px -6% 0px', threshold: 0.05 }
        );

        root.classList.add('js');
        reveals.forEach((el) => io.observe(el));

        // If nothing was observed (hidden iframe, zero-size preview),
        // stop hiding content and show it.
        window.setTimeout(() => {
          if (!document.querySelector('.reveal.in')) revealAll();
        }, 1200);
      } catch {
        revealAll();
      }
    } else {
      revealAll();
    }
  }

  /* ── year ──────────────────────────────────────────────────── */
  document.querySelectorAll('[data-year]').forEach((el) => {
    el.textContent = String(new Date().getFullYear());
  });
})();
