/* ==========================================================================
   Votex GitHub Pages Interactive Script
   ========================================================================== */

(() => {
  "use strict";

  // 1. Theme switcher (obsidian dark default, fresh sage light optional)
  const root = document.documentElement;
  const themeBtn = document.getElementById("theme-toggle");
  const sunIcon = document.getElementById("theme-icon-sun");
  const moonIcon = document.getElementById("theme-icon-moon");

  const applyTheme = (theme) => {
    if (theme === "light") {
      root.setAttribute("data-theme", "light");
      if (sunIcon) sunIcon.setAttribute("hidden", "");
      if (moonIcon) moonIcon.removeAttribute("hidden");
    } else {
      root.removeAttribute("data-theme");
      if (sunIcon) sunIcon.removeAttribute("hidden");
      if (moonIcon) moonIcon.setAttribute("hidden", "");
    }
  };

  try {
    const savedTheme = localStorage.getItem("votex_docs_theme");
    if (savedTheme === "light") applyTheme("light");
  } catch {
    // Storage access may be restricted in private frames
  }

  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const next = root.getAttribute("data-theme") === "light" ? "dark" : "light";
      applyTheme(next);
      try {
        localStorage.setItem("votex_docs_theme", next);
      } catch {
        // Non-fatal
      }
    });
  }

  // 2. Close mobile popover on anchor click
  const mobileMenu = document.getElementById("mobile-nav");
  if (mobileMenu) {
    mobileMenu.querySelectorAll("a").forEach((link) => {
      link.addEventListener("click", () => {
        if (typeof mobileMenu.hidePopover === "function") {
          try {
            mobileMenu.hidePopover();
          } catch {
            // Already closed
          }
        }
      });
    });
  }

  // 3. Interactive App Preview Tabs
  const previewTabs = document.querySelectorAll(".preview-tab");
  const previewPanels = document.querySelectorAll(".preview-panel");

  previewTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const targetId = tab.getAttribute("aria-controls");
      previewTabs.forEach((t) => t.setAttribute("aria-selected", String(t === tab)));
      previewPanels.forEach((panel) => {
        const active = panel.id === targetId;
        panel.classList.toggle("is-active", active);
        if (active) {
          panel.removeAttribute("hidden");
        } else {
          panel.setAttribute("hidden", "");
        }
      });
    });
  });

  // 4. Interactive Smart Routing Simulator
  const routeChips = document.querySelectorAll(".route-chip");
  const routeResult = document.querySelector(".router-result");
  const domainLabel = document.getElementById("route-domain-label");
  const reasonLabel = document.getElementById("route-reason-label");
  const modeBadge = document.getElementById("route-mode-badge");

  const modeLabels = {
    direct: "DIRECT (Напрямую)",
    proxy: "PROXY (Туннель VPS)",
    block: "BLOCK (Отклонён)",
  };

  routeChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      routeChips.forEach((c) => c.setAttribute("aria-pressed", String(c === chip)));
      const domain = chip.getAttribute("data-domain") || "";
      const mode = chip.getAttribute("data-mode") || "direct";
      const reason = chip.getAttribute("data-reason") || "";

      if (routeResult) {
        routeResult.classList.add("is-updating");
        setTimeout(() => routeResult.classList.remove("is-updating"), 180);
      }
      if (domainLabel) domainLabel.textContent = domain;
      if (reasonLabel) reasonLabel.textContent = reason;
      if (modeBadge) {
        modeBadge.textContent = modeLabels[mode] || mode.toUpperCase();
        modeBadge.className = `route-badge mono ${mode}`;
      }
    });
  });

  // 5. Accessible FAQ Accordion
  const faqTriggers = document.querySelectorAll(".faq-trigger");
  faqTriggers.forEach((trigger) => {
    trigger.addEventListener("click", () => {
      const panelId = trigger.getAttribute("aria-controls");
      const panel = panelId ? document.getElementById(panelId) : null;
      const expanded = trigger.getAttribute("aria-expanded") === "true";

      trigger.setAttribute("aria-expanded", String(!expanded));
      if (panel) {
        panel.classList.toggle("is-open", !expanded);
      }
    });
  });

  // 6. Silky Staggered Spring Scroll-Reveal & Scroll Progress Fallback
  const prefersReducedMotion =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const revealEls = document.querySelectorAll(".reveal-on-scroll");

  if (!prefersReducedMotion && "IntersectionObserver" in window && revealEls.length > 0) {
    // Assign natural stagger within each grid/list parent
    const parentGroups = new Map();
    revealEls.forEach((el) => {
      const parent = el.parentElement || document.body;
      const idx = parentGroups.get(parent) || 0;
      el.style.setProperty("--stagger", `${Math.min(idx * 75, 360)}ms`);
      parentGroups.set(parent, idx + 1);
    });

    root.classList.add("motion-ready");

    const observer = new IntersectionObserver(
      (entries, obs) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-visible");
            obs.unobserve(entry.target);
          }
        });
      },
      { threshold: 0.08, rootMargin: "0px 0px -28px 0px" }
    );

    revealEls.forEach((el) => observer.observe(el));
  } else {
    revealEls.forEach((el) => el.classList.add("is-visible"));
  }

  // Fallback scroll progress indicator if CSS scroll() timeline is unsupported
  const scrollBar = document.getElementById("scroll-progress");
  const supportsScrollTimeline =
    typeof CSS !== "undefined" && CSS.supports("animation-timeline: scroll()");
  if (scrollBar && !supportsScrollTimeline && !prefersReducedMotion) {
    const updateScrollProgress = () => {
      const maxScroll = Math.max(
        document.documentElement.scrollHeight - window.innerHeight,
        1
      );
      const ratio = Math.min(1, Math.max(0, window.scrollY / maxScroll));
      scrollBar.style.transform = `scaleX(${ratio})`;
    };
    window.addEventListener("scroll", updateScrollProgress, { passive: true });
    updateScrollProgress();
  }

  // 7. Live GitHub Release Metadata Hydration
  const hydrateReleaseInfo = async () => {
    try {
      const resp = await fetch("https://api.github.com/repos/Yabl1ch/Votex/releases/latest", {
        headers: { Accept: "application/vnd.github.v3+json" },
      });
      if (!resp.ok) return;
      const data = await resp.json();

      const tag = data.tag_name || "v1.0.4";
      const headerVer = document.getElementById("header-version");
      const liveVer = document.getElementById("live-version");
      if (headerVer) headerVer.textContent = tag;
      if (liveVer) liveVer.textContent = tag;

      if (Array.isArray(data.assets)) {
        const exe = data.assets.find((a) => a.name && a.name.toLowerCase().endsWith(".exe"));
        const zip = data.assets.find((a) => a.name && a.name.toLowerCase().endsWith(".zip"));

        if (exe) {
          const heroBtn = document.getElementById("hero-download-btn");
          const heroPill = document.getElementById("hero-release-pill");
          if (heroBtn && exe.browser_download_url) {
            heroBtn.setAttribute("href", exe.browser_download_url);
          }
          if (heroPill && typeof exe.size === "number") {
            const mb = (exe.size / (1024 * 1024)).toFixed(1);
            heroPill.textContent = `MIT License • ${mb} МБ`;
          }
        }
        if (zip) {
          const zipBtn = document.getElementById("portable-download-btn");
          if (zipBtn && zip.browser_download_url) {
            zipBtn.setAttribute("href", zip.browser_download_url);
          }
        }
      }
    } catch {
      // Offline or rate-limited: graceful static fallback already present
    }
  };

  hydrateReleaseInfo();
})();
