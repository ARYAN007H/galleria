/* Galleria Expressive — the monograph
   Storage access is guarded: sandboxed previews and blocked
   localStorage must never abort the rest of the page. */
(() => {
  const root = document.documentElement;
  const themeMeta = document.querySelector('meta[name="theme-color"]');
  const themeToggle = document.querySelector('[data-theme-toggle]');
  const themeLabel = document.querySelector('[data-theme-label]');

  const readTheme = () => {
    try { return localStorage.getItem('galleria-theme'); } catch { return null; }
  };
  const saveTheme = (theme) => {
    try { localStorage.setItem('galleria-theme', theme); } catch { /* ignore */ }
  };

  const applyTheme = (theme, persist) => {
    const dark = theme === 'dark';
    root.dataset.theme = dark ? 'dark' : 'light';
    root.style.colorScheme = dark ? 'dark' : 'light';
    if (themeMeta) themeMeta.setAttribute('content', dark ? '#14110e' : '#f3ede2');
    if (themeToggle) {
      themeToggle.setAttribute('aria-pressed', String(dark));
      themeToggle.setAttribute('aria-label', dark ? 'Switch to the day edition' : 'Switch to the night edition');
    }
    if (themeLabel) themeLabel.textContent = dark ? 'Day' : 'Night';
    if (persist) saveTheme(dark ? 'dark' : 'light');
  };

  const storedTheme = readTheme();
  applyTheme(storedTheme === 'dark' ? 'dark' : 'light', false);

  if (themeToggle) {
    themeToggle.addEventListener('click', () => {
      applyTheme(root.dataset.theme === 'dark' ? 'light' : 'dark', true);
    });
  }

  /* ── masthead + reading progress ───────────────────────────── */
  const masthead = document.getElementById('masthead');
  const progress = document.querySelector('.read-progress i');
  const parallaxEls = Array.from(document.querySelectorAll('[data-parallax]'));
  let scrollQueued = false;

  const syncScroll = () => {
    scrollQueued = false;
    const y = window.scrollY || window.pageYOffset;
    if (masthead) masthead.classList.toggle('is-scrolled', y > 24);
    if (progress) {
      const max = root.scrollHeight - window.innerHeight;
      const ratio = max > 0 ? Math.min(1, Math.max(0, y / max)) : 0;
      progress.style.transform = `scaleX(${ratio})`;
    }
    if (parallaxEls.length) {
      const vh = window.innerHeight;
      parallaxEls.forEach((el) => {
        const rect = el.getBoundingClientRect();
        if (rect.bottom < -160 || rect.top > vh + 160) return;
        const mid = rect.top + rect.height / 2;
        const shift = ((mid - vh / 2) / vh) * Number(el.dataset.parallax || 12);
        el.style.setProperty('--py', `${(-shift).toFixed(2)}px`);
      });
    }
  };

  const onScroll = () => {
    if (scrollQueued) return;
    scrollQueued = true;
    requestAnimationFrame(syncScroll);
  };
  window.addEventListener('scroll', onScroll, { passive: true });
  window.addEventListener('resize', onScroll, { passive: true });
  syncScroll();

  /* ── reveal on scroll ──────────────────────────────────────────
     The `.js` class is only added when an observer exists, so a
     blocked script leaves every section visible.                  */
  const reveals = Array.from(document.querySelectorAll('[data-reveal]'));
  const revealAll = () => reveals.forEach((el) => el.classList.add('is-in'));

  if (reveals.length) {
    if ('IntersectionObserver' in window) {
      try {
        const io = new IntersectionObserver(
          (entries) => {
            entries.forEach((entry) => {
              if (entry.isIntersecting) {
                entry.target.classList.add('is-in');
                io.unobserve(entry.target);
              }
            });
          },
          { rootMargin: '0px 0px -7% 0px', threshold: 0.04 }
        );

        root.classList.add('js');
        reveals.forEach((el) => io.observe(el));
      } catch {
        revealAll();
      }
    } else {
      revealAll();
    }
  }

  /* ── chapter rail ───────────────────────────────────────────── */
  const railLinks = Array.from(document.querySelectorAll('[data-rail]'));
  const railSections = railLinks
    .map((link) => document.getElementById(link.dataset.rail))
    .filter(Boolean);

  if (railLinks.length && railSections.length && 'IntersectionObserver' in window) {
    try {
      const railObserver = new IntersectionObserver(
        (entries) => {
          entries.forEach((entry) => {
            if (!entry.isIntersecting) return;
            railLinks.forEach((link) => {
              const active = link.dataset.rail === entry.target.id;
              link.classList.toggle('is-active', active);
              if (active) link.setAttribute('aria-current', 'true');
              else link.removeAttribute('aria-current');
            });
          });
        },
        { rootMargin: '-32% 0px -55% 0px', threshold: 0 }
      );
      railSections.forEach((section) => railObserver.observe(section));
    } catch { /* rail is decorative navigation; content still works */ }
  }

  /* ── contents hover plate ───────────────────────────────────── */
  const tocFloat = document.querySelector('.toc-float');
  const tocFloatImg = tocFloat ? tocFloat.querySelector('img') : null;
  const tocRows = Array.from(document.querySelectorAll('.toc-row'));
  const finePointer = window.matchMedia && window.matchMedia('(pointer: fine)').matches;

  if (tocFloat && tocFloatImg && finePointer && tocRows.length) {
    let px = 0;
    let py = 0;
    let frame = 0;

    const placeFloat = () => {
      frame = 0;
      const width = tocFloat.offsetWidth || 260;
      const height = tocFloat.offsetHeight || 180;
      const x = Math.min(Math.max(px + 26, 14), window.innerWidth - width - 14);
      const y = Math.min(Math.max(py - height / 2, 14), window.innerHeight - height - 14);
      tocFloat.style.transform = `translate3d(${x}px, ${y}px, 0)`;
    };

    const moveFloat = (event) => {
      px = event.clientX;
      py = event.clientY;
      if (!frame) frame = requestAnimationFrame(placeFloat);
    };

    tocRows.forEach((row) => {
      row.addEventListener('pointerenter', (event) => {
        const image = row.dataset.img;
        if (image) tocFloatImg.src = image;
        tocFloat.classList.add('on');
        px = event.clientX;
        py = event.clientY;
        placeFloat();
      });
      row.addEventListener('pointermove', moveFloat);
      row.addEventListener('pointerleave', () => tocFloat.classList.remove('on'));
    });
  }

  /* ── exhibition lighting ────────────────────────────────────── */
  const gallery = document.getElementById('exhibition');
  const lightButtons = Array.from(document.querySelectorAll('button[data-gallery-light]'));
  const lightName = document.querySelector('[data-light-name]');
  const lightNames = { daylight: 'Daylight', warm: 'Warm Spot', obsidian: 'Obsidian' };

  if (gallery && lightButtons.length) {
    lightButtons.forEach((button) => {
      button.addEventListener('click', () => {
        const light = button.dataset.galleryLight;
        if (!lightNames[light]) return;
        gallery.dataset.galleryLight = light;
        lightButtons.forEach((other) => {
          other.setAttribute('aria-pressed', String(other === button));
        });
        if (lightName) lightName.textContent = lightNames[light];
      });
    });
  }

  /* ── colophon year ──────────────────────────────────────────── */
  document.querySelectorAll('[data-year]').forEach((el) => {
    el.textContent = String(new Date().getFullYear());
  });
})();
