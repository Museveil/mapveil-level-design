// Mapveil Level Design — Interactive Guide Script
// Handles image hotspot tooltips, "show all labels", legend sync,
// figure sub-tabs, theme toggle, shortcut filter, and TOC scroll spy.

(function () {
  const tooltip = document.getElementById('mv-tooltip');
  const ttNum = tooltip.querySelector('.tt-num');
  const ttTitle = tooltip.querySelector('.tt-title');
  const ttBody = tooltip.querySelector('.tt-body');
  const ttMeta = tooltip.querySelector('.tt-meta');
  const ttShortcut = tooltip.querySelector('.tt-shortcut');
  const ttNote = tooltip.querySelector('.tt-note');

  // Auto-detect page language (`en` default, `id` for Bahasa Indonesia)
  const LANG = (document.documentElement.lang || 'en').toLowerCase().startsWith('id') ? 'id' : 'en';
  const I18N = LANG === 'id'
    ? {
        closeTooltip: 'Tutup penjelasan',
        showLabels: 'Tampilkan semua label',
        hideLabels: 'Sembunyikan label',
        showAllTop: 'Tampilkan Semua Label',
        hideAllTop: 'Sembunyikan Tooltip Gambar',
        showAllShort: 'Label',
        hideAllShort: 'Tutup',
        lightMode: 'Mode Terang',
        darkMode: 'Mode Gelap',
        lightShort: 'Terang',
        darkShort: 'Gelap',
        sidebarLabel: 'Halaman Panduan',
        sidebarToggle: 'Ciutkan atau lebarkan sidebar',
        shortcutSuffix: 'pintasan',
      }
    : {
        closeTooltip: 'Close tooltip',
        showLabels: 'Show all labels',
        hideLabels: 'Hide labels',
        showAllTop: 'Show All Labels',
        hideAllTop: 'Hide Image Labels',
        showAllShort: 'Labels',
        hideAllShort: 'Hide',
        lightMode: 'Light Mode',
        darkMode: 'Dark Mode',
        lightShort: 'Light',
        darkShort: 'Dark',
        sidebarLabel: 'Guide Pages',
        sidebarToggle: 'Collapse or expand sidebar',
        shortcutSuffix: 'shortcuts',
      };

  // Tooltip close button (useful on mobile bottom sheet & pinned desktop cards)
  let ttClose = tooltip.querySelector('.tt-close');
  if (!ttClose) {
    const ttHead = tooltip.querySelector('.tt-head');
    ttClose = document.createElement('button');
    ttClose.type = 'button';
    ttClose.className = 'tt-close';
    ttClose.setAttribute('aria-label', I18N.closeTooltip);
    ttClose.textContent = '×';
    ttClose.addEventListener('click', (e) => {
      e.stopPropagation();
      hideTooltip(true);
    });
    if (ttHead) ttHead.appendChild(ttClose);
  }

  let activePin = null;
  let pinned = false;

  function positionTooltip(anchor) {
    if (!anchor) return;
    if (window.innerWidth <= 640) {
      // Bottom-sheet layout controlled via CSS on mobile portrait
      tooltip.style.left = '';
      tooltip.style.top = '';
      return;
    }
    const rect = anchor.getBoundingClientRect();
    const tw = tooltip.offsetWidth || 310;
    const th = tooltip.offsetHeight || 130;
    const margin = 12;

    let left = rect.left + rect.width / 2 - tw / 2;
    if (left < margin) left = margin;
    if (left + tw > window.innerWidth - margin) {
      left = Math.max(margin, window.innerWidth - tw - margin);
    }

    let top = rect.top - th - 12;
    if (top < margin + 52) {
      top = rect.bottom + 12;
    }
    if (top + th > window.innerHeight - margin) {
      top = Math.max(margin, window.innerHeight - th - margin);
    }

    tooltip.style.left = `${Math.round(left)}px`;
    tooltip.style.top = `${Math.round(top)}px`;
  }

  function clearActiveState() {
    document.querySelectorAll('.hotspot.is-active').forEach((el) => el.classList.remove('is-active'));
    document.querySelectorAll('.legend-item.is-active').forEach((el) => el.classList.remove('is-active'));
  }

  function showTooltip(pin, lock) {
    if (!pin) return;
    clearActiveState();
    activePin = pin;
    pinned = Boolean(lock);

    const num = pin.dataset.num || '';
    const title = pin.dataset.title || '';
    const desc = pin.dataset.desc || '';
    const shortcut = pin.dataset.shortcut || '';
    const note = pin.dataset.note || '';

    ttNum.textContent = num;
    ttTitle.textContent = title;
    ttBody.textContent = desc;

    const hasMeta = Boolean(shortcut || note);
    ttMeta.style.display = hasMeta ? 'flex' : 'none';
    ttShortcut.style.display = shortcut ? 'inline-block' : 'none';
    ttShortcut.textContent = shortcut;
    ttNote.style.display = note ? 'inline-block' : 'none';
    ttNote.textContent = note;

    pin.classList.add('is-active');

    const fig = pin.closest('.figure-box');
    const panel = pin.closest('.stage-panel');
    const scope = panel || fig;
    if (fig) {
      const targetLegend = fig.querySelector(
        panel
          ? `.legend-item[data-panel="${panel.dataset.panel}"][data-num="${num}"]`
          : `.legend-item[data-num="${num}"]`
      );
      if (targetLegend) targetLegend.classList.add('is-active');
    }

    tooltip.classList.toggle('pinned', pinned);
    tooltip.classList.add('visible');
    tooltip.setAttribute('aria-hidden', 'false');
    positionTooltip(pin);
    void scope;
  }

  function hideTooltip(force) {
    if (pinned && !force) return;
    pinned = false;
    activePin = null;
    clearActiveState();
    tooltip.classList.remove('visible', 'pinned');
    tooltip.setAttribute('aria-hidden', 'true');
  }

  // Build legend & mini-label pills automatically from each figure's hotspot buttons
  document.querySelectorAll('.figure-box').forEach((fig) => {
    const legendContainer = fig.querySelector('.fig-legend');
    const pins = Array.from(fig.querySelectorAll('.hotspot'));

    pins.forEach((pin) => {
      // Accessibility label only (omit native `title` so the browser never draws
      // a duplicate sharp-rectangle tooltip over our custom floating tooltip).
      if (!pin.getAttribute('aria-label')) {
        pin.setAttribute('aria-label', `${pin.dataset.num}. ${pin.dataset.title}`);
      }
      pin.removeAttribute('title');

      // Render visible hotspot number inside the circular pin
      pin.textContent = '';
      const numSpan = document.createElement('span');
      numSpan.className = 'hotspot-num';
      numSpan.textContent = pin.dataset.num || '';
      pin.appendChild(numSpan);

      // Edge-aware mini label for "Tampilkan semua label" mode
      const x = parseFloat(pin.style.left) || 50;
      const y = parseFloat(pin.style.top) || 50;
      if (y > 78) pin.classList.add('edge-top');
      if (x < 22) pin.classList.add('edge-left');
      if (x > 78) pin.classList.add('edge-right');

      const mini = document.createElement('span');
      mini.className = 'hotspot-mini';
      mini.textContent = pin.dataset.title || pin.dataset.short || '';
      pin.appendChild(mini);

      pin.addEventListener('mouseenter', () => {
        if (!pinned) showTooltip(pin, false);
      });
      pin.addEventListener('mouseleave', () => {
        if (!pinned) hideTooltip(false);
      });
      pin.addEventListener('focus', () => showTooltip(pin, false));
      pin.addEventListener('blur', () => {
        if (!pinned) hideTooltip(false);
      });
      pin.addEventListener('click', (e) => {
        e.stopPropagation();
        if (pinned && activePin === pin) {
          hideTooltip(true);
        } else {
          showTooltip(pin, true);
        }
      });

      if (legendContainer) {
        const panel = pin.closest('.stage-panel');
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'legend-item';
        btn.dataset.num = pin.dataset.num || '';
        if (panel) {
          btn.dataset.panel = panel.dataset.panel;
          if (!panel.classList.contains('active')) btn.style.display = 'none';
        }
        btn.innerHTML =
          `<span class="legend-num">${escapeHtml(pin.dataset.num || '')}</span>` +
          `<span><span class="legend-title">${escapeHtml(pin.dataset.title || '')}</span>` +
          `<span class="legend-short">${escapeHtml(pin.dataset.short || pin.dataset.desc || '')}</span></span>`;
        btn.addEventListener('mouseenter', () => {
          if (!pinned) showTooltip(pin, false);
        });
        btn.addEventListener('mouseleave', () => {
          if (!pinned) hideTooltip(false);
        });
        btn.addEventListener('click', (e) => {
          e.stopPropagation();
          pin.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
          showTooltip(pin, true);
        });
        legendContainer.appendChild(btn);
      }
    });

    // "Tampilkan semua label" button
    const toggleBtn = fig.querySelector('[data-action="toggle-labels"]');
    if (toggleBtn) {
      toggleBtn.textContent = I18N.showLabels;
      toggleBtn.addEventListener('click', () => {
        const on = fig.classList.toggle('show-all');
        toggleBtn.classList.toggle('active', on);
        toggleBtn.textContent = on ? I18N.hideLabels : I18N.showLabels;
      });
    }

    // Sub-tabs inside multi-tab figure (e.g. Tilesets)
    const tabs = Array.from(fig.querySelectorAll('.fig-tab'));
    if (tabs.length) {
      tabs.forEach((tab) => {
        tab.addEventListener('click', () => {
          hideTooltip(true);
          const target = tab.dataset.target;
          tabs.forEach((t) => t.classList.toggle('active', t === tab));
          fig.querySelectorAll('.stage-panel').forEach((p) => {
            p.classList.toggle('active', p.dataset.panel === target);
          });
          if (legendContainer) {
            legendContainer.querySelectorAll('.legend-item').forEach((li) => {
              li.style.display = li.dataset.panel === target ? 'flex' : 'none';
            });
          }
        });
      });
    }
  });

  // Dismiss pinned tooltip on outside click / Escape / reposition on scroll
  document.addEventListener('click', () => {
    if (pinned) hideTooltip(true);
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') hideTooltip(true);
  });
  const repositionActiveTooltip = () => {
    if (activePin && tooltip.classList.contains('visible')) {
      positionTooltip(activePin);
    }
  };
  window.addEventListener('scroll', repositionActiveTooltip, { passive: true });
  const mainScroller = document.querySelector('main');
  if (mainScroller) {
    mainScroller.addEventListener('scroll', repositionActiveTooltip, { passive: true });
  }
  window.addEventListener('resize', repositionActiveTooltip);

  // Theme toggle (Dark / Light)
  const themeBtn = document.getElementById('theme-toggle');
  if (themeBtn) {
    const applyTheme = (mode) => {
      document.documentElement.setAttribute('data-theme', mode);
      themeBtn.textContent = mode === 'light' ? I18N.darkMode : I18N.lightMode;
      try {
        localStorage.setItem('mv-guide-theme', mode);
      } catch (_) {}
    };
    let saved = 'dark';
    try {
      saved = localStorage.getItem('mv-guide-theme') || 'dark';
    } catch (_) {}
    applyTheme(saved);
    themeBtn.addEventListener('click', () => {
      const next = document.documentElement.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
      applyTheme(next);
    });
  }

  // Global "tampilkan semua label" button in topbar
  const allLabelsBtn = document.getElementById('all-labels-toggle');
  if (allLabelsBtn) {
    let globalOn = false;
    allLabelsBtn.addEventListener('click', () => {
      globalOn = !globalOn;
      allLabelsBtn.classList.toggle('active', globalOn);
      allLabelsBtn.textContent = globalOn ? I18N.hideAllTop : I18N.showAllTop;
      document.querySelectorAll('.figure-box').forEach((fig) => {
        fig.classList.toggle('show-all', globalOn);
        const btn = fig.querySelector('[data-action="toggle-labels"]');
        if (btn) {
          btn.classList.toggle('active', globalOn);
          btn.textContent = globalOn ? I18N.hideLabels : I18N.showLabels;
        }
      });
    });
  }

  // Mobile sidebar drawer + desktop collapse/expand rail + backdrop + custom rail tooltip
  const mobileBtn = document.getElementById('mobile-toc-btn');
  const sidebar = document.getElementById('sidebar');
  if (sidebar) {
    // Wrap link label text in .toc-text so collapsed rail hides text cleanly
    sidebar.querySelectorAll('.toc a').forEach((a) => {
      if (!a.querySelector('.toc-text')) {
        const numEl = a.querySelector('.toc-num');
        const labelText = Array.from(a.childNodes)
          .filter((n) => n !== numEl)
          .map((n) => n.textContent)
          .join('')
          .trim();
        a.dataset.railLabel = labelText;
        Array.from(a.childNodes).forEach((n) => {
          if (n !== numEl) n.remove();
        });
        const span = document.createElement('span');
        span.className = 'toc-text';
        span.textContent = labelText;
        a.appendChild(span);
      }
      a.setAttribute('aria-label', a.dataset.railLabel || a.textContent.trim());
    });

    // Inject crisp sidebar header with collapse/expand button
    if (!sidebar.querySelector('.sidebar-head')) {
      const head = document.createElement('div');
      head.className = 'sidebar-head';
      const oldLabel = sidebar.querySelector('.sidebar-label');
      const labelEl = document.createElement('span');
      labelEl.className = 'sidebar-label';
      labelEl.textContent = oldLabel ? oldLabel.textContent : I18N.sidebarLabel;
      if (oldLabel) oldLabel.remove();

      const cBtn = document.createElement('button');
      cBtn.type = 'button';
      cBtn.className = 'sidebar-collapse-btn';
      cBtn.setAttribute('aria-label', I18N.sidebarToggle);
      cBtn.innerHTML =
        '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
        '<rect x="3" y="4" width="18" height="16" rx="2"/>' +
        '<line x1="9" y1="4" x2="9" y2="20"/>' +
        '<polyline points="15 10 12 12 15 14"/>' +
        '</svg>';
      head.appendChild(labelEl);
      head.appendChild(cBtn);
      sidebar.insertBefore(head, sidebar.firstChild);

      const applyCollapsed = (on) => {
        document.documentElement.classList.toggle('sidebar-collapsed', on);
        cBtn.setAttribute('aria-expanded', String(!on));
        try {
          localStorage.setItem('mv-guide-sidebar-collapsed', on ? '1' : '0');
        } catch (_) {}
      };
      let savedCollapsed = false;
      try {
        savedCollapsed = localStorage.getItem('mv-guide-sidebar-collapsed') === '1';
      } catch (_) {}
      applyCollapsed(savedCollapsed);
      cBtn.addEventListener('click', () => {
        const next = !document.documentElement.classList.contains('sidebar-collapsed');
        applyCollapsed(next);
        if (railTip) railTip.classList.remove('visible');
      });
    }

    // Custom rounded tooltip when hovering icons in collapsed desktop rail
    let railTip = document.getElementById('mv-rail-tip');
    if (!railTip) {
      railTip = document.createElement('div');
      railTip.id = 'mv-rail-tip';
      document.body.appendChild(railTip);
    }
    sidebar.querySelectorAll('.toc a').forEach((a) => {
      a.addEventListener('mouseenter', () => {
        if (
          window.innerWidth <= 980 ||
          !document.documentElement.classList.contains('sidebar-collapsed')
        ) {
          return;
        }
        const rect = a.getBoundingClientRect();
        railTip.textContent = a.dataset.railLabel || '';
        railTip.style.left = `${Math.round(rect.right + 10)}px`;
        railTip.style.top = `${Math.round(rect.top + rect.height / 2 - 14)}px`;
        railTip.classList.add('visible');
      });
      a.addEventListener('mouseleave', () => {
        railTip.classList.remove('visible');
      });
    });

    // Backdrop for mobile drawer
    let backdrop = document.getElementById('mv-sidebar-backdrop');
    if (!backdrop) {
      backdrop = document.createElement('div');
      backdrop.id = 'mv-sidebar-backdrop';
      document.body.appendChild(backdrop);
    }
    const setDrawer = (open) => {
      sidebar.classList.toggle('open', open);
      backdrop.classList.toggle('open', open);
      if (mobileBtn) mobileBtn.setAttribute('aria-expanded', String(open));
    };

    if (mobileBtn) {
      mobileBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        setDrawer(!sidebar.classList.contains('open'));
      });
    }
    backdrop.addEventListener('click', () => setDrawer(false));
    sidebar.querySelectorAll('a').forEach((a) => {
      a.addEventListener('click', () => setDrawer(false));
    });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && sidebar.classList.contains('open')) setDrawer(false);
    });
    document.addEventListener('click', (e) => {
      if (sidebar.classList.contains('open') && !sidebar.contains(e.target) && e.target !== mobileBtn) {
        setDrawer(false);
      }
    });
  }

  // Shorten topbar button labels on narrow mobile portrait screens so nothing clips
  const allLabelsCompactSync = () => {
    const narrow = window.innerWidth <= 640;
    const tbTheme = document.getElementById('theme-toggle');
    if (tbTheme) {
      const isLight = document.documentElement.getAttribute('data-theme') === 'light';
      tbTheme.textContent = narrow
        ? (isLight ? I18N.darkShort : I18N.lightShort)
        : (isLight ? I18N.darkMode : I18N.lightMode);
    }
    const tbLabels = document.getElementById('all-labels-toggle');
    if (tbLabels) {
      const active = tbLabels.classList.contains('active');
      tbLabels.textContent = narrow
        ? (active ? I18N.hideAllShort : I18N.showAllShort)
        : (active ? I18N.hideAllTop : I18N.showAllTop);
    }
  };
  window.addEventListener('resize', allLabelsCompactSync);
  if (document.getElementById('theme-toggle')) {
    document.getElementById('theme-toggle').addEventListener('click', () => setTimeout(allLabelsCompactSync, 0));
  }
  if (document.getElementById('all-labels-toggle')) {
    document.getElementById('all-labels-toggle').addEventListener('click', () => setTimeout(allLabelsCompactSync, 0));
  }
  allLabelsCompactSync();

  // Shortcut table live filter
  const scInput = document.getElementById('shortcut-filter');
  const scCount = document.getElementById('shortcut-count');
  const scRows = Array.from(document.querySelectorAll('#shortcut-table tbody tr'));
  if (scInput && scRows.length) {
    const updateFilter = () => {
      const q = scInput.value.trim().toLowerCase();
      let shown = 0;
      scRows.forEach((tr) => {
        const hit = !q || tr.textContent.toLowerCase().includes(q);
        tr.style.display = hit ? '' : 'none';
        if (hit) shown += 1;
      });
      if (scCount) scCount.textContent = `${shown} / ${scRows.length} ${I18N.shortcutSuffix}`;
    };
    scInput.addEventListener('input', updateFilter);
    updateFilter();
  }

  // Multi-page sidebar active highlight (by filename) + optional same-page scroll spy
  const currentFile = (location.pathname.split('/').pop() || 'index.html').toLowerCase();
  const tocLinks = Array.from(document.querySelectorAll('.toc a'));
  tocLinks.forEach((a) => {
    const href = (a.getAttribute('href') || '').toLowerCase();
    if (!href.startsWith('#') && href === currentFile) {
      a.classList.add('active');
    }
  });
  const sections = tocLinks
    .filter((a) => (a.getAttribute('href') || '').startsWith('#'))
    .map((a) => document.querySelector(a.getAttribute('href')))
    .filter(Boolean);
  if ('IntersectionObserver' in window && sections.length) {
    const io = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((en) => en.isIntersecting)
          .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
        if (visible.length) {
          const id = '#' + visible[0].target.id;
          tocLinks.forEach((a) => a.classList.toggle('active', a.getAttribute('href') === id));
        }
      },
      { rootMargin: '-15% 0px -65% 0px', threshold: 0 }
    );
    sections.forEach((sec) => io.observe(sec));
  }

  function escapeHtml(str) {
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }
})();
