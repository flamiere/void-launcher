(() => {
  "use strict";

  const tauriCore = window.__TAURI__?.core;
  const tauriEvent = window.__TAURI__?.event;
  const tauriWindowApi = window.__TAURI__?.window;
  const tauriDialog = window.__TAURI__?.dialog;
  const appWindow = tauriWindowApi?.getCurrentWindow ? tauriWindowApi.getCurrentWindow() : null;

  let isInstalling = false;
  let installedExePath = "";

  const screens = {
    setup: document.getElementById("screen-setup"),
    installing: document.getElementById("screen-installing"),
    done: document.getElementById("screen-done"),
  };

  const els = {
    releaseVersion: document.getElementById("release-version"),
    installPath: document.getElementById("install-path"),
    chkDesktop: document.getElementById("chk-desktop"),
    chkStartMenu: document.getElementById("chk-start-menu"),
    btnBrowse: document.getElementById("btn-browse"),
    btnInstall: document.getElementById("btn-install"),
    btnMin: document.getElementById("btn-minimize"),
    btnClose: document.getElementById("btn-close"),
    lockHint: document.getElementById("install-lock-hint"),
    stageSpinner: document.getElementById("stage-spinner"),
    progressStage: document.getElementById("progress-stage"),
    progressPercent: document.getElementById("progress-percent"),
    progressTrack: document.querySelector(".progress-track"),
    progressFill: document.getElementById("progress-fill"),
    progressDetail: document.getElementById("progress-detail"),
    stepFiles: document.getElementById("step-files"),
    stepRegistry: document.getElementById("step-registry"),
    stepShortcuts: document.getElementById("step-shortcuts"),
    btnRetryBack: document.getElementById("btn-retry-back"),
    doneInstallPath: document.getElementById("done-install-path"),
    doneShortcutsSummary: document.getElementById("done-shortcuts-summary"),
    btnFinishClose: document.getElementById("btn-finish-close"),
    btnLaunch: document.getElementById("btn-launch"),
  };

  function setScreen(name) {
    for (const [key, node] of Object.entries(screens)) {
      if (node) node.classList.toggle("active", key === name);
    }
  }

  function setInstallingLock(locked) {
    isInstalling = locked;
    if (els.btnClose) {
      els.btnClose.disabled = locked;
      els.btnClose.title = locked ? "Дождитесь завершения установки" : "Закрыть";
    }
  }

  function flashCloseBlockedHint() {
    if (!els.lockHint) return;
    els.lockHint.textContent = "Дождитесь завершения установки";
    els.lockHint.classList.add("warning-flash");
    setTimeout(() => {
      if (els.lockHint) {
        els.lockHint.classList.remove("warning-flash");
        els.lockHint.textContent = "";
      }
    }, 1800);
  }

  function updateStepPills(stageKey) {
    const order = ["files", "registry", "shortcuts"];
    const idx = Math.max(0, order.indexOf(stageKey));
    const map = [els.stepFiles, els.stepRegistry, els.stepShortcuts];
    map.forEach((el, i) => {
      if (!el) return;
      el.classList.toggle("done", i < idx);
      el.classList.toggle("active", i === idx);
    });
  }

  function updateProgressUi({ percent, stage_key, stage_label, detail }) {
    const clamped = Math.max(0, Math.min(100, Number(percent) || 0));
    if (els.progressPercent) els.progressPercent.textContent = `${clamped}%`;
    if (els.progressFill) els.progressFill.style.width = `${clamped}%`;
    if (els.progressTrack) els.progressTrack.setAttribute("aria-valuenow", String(clamped));
    if (els.progressStage && stage_label) els.progressStage.textContent = stage_label;
    if (els.progressDetail && detail) {
      els.progressDetail.textContent = detail;
      els.progressDetail.classList.remove("error-text");
    }
    if (stage_key) updateStepPills(stage_key);
  }

  // Drifting background particles (paused automatically under prefers-reduced-motion)
  function initParticles() {
    const canvas = document.getElementById("particle-canvas");
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const motionQuery = window.matchMedia("(prefers-reduced-motion: reduce)");
    let rafId = null;

    function resize() {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;
    }
    resize();
    window.addEventListener("resize", resize);

    const particles = Array.from({ length: 22 }, (_, i) => ({
      x: ((i * 73) % 100) / 100 * canvas.width,
      y: ((i * 41) % 100) / 100 * canvas.height,
      r: 1.4 + (i % 4) * 0.65,
      vx: ((i % 2 === 0 ? 1 : -1) * (0.12 + (i % 3) * 0.06)),
      vy: -(0.16 + (i % 5) * 0.06),
      alpha: 0.16 + (i % 4) * 0.07,
      hue: i % 2 === 0 ? "168, 85, 247" : "139, 92, 246",
    }));

    function drawStaticFrame() {
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      for (const p of particles) {
        ctx.beginPath();
        ctx.fillStyle = `rgba(${p.hue}, ${p.alpha})`;
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    function tick() {
      rafId = null;
      if (motionQuery.matches || document.hidden) return;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      for (const p of particles) {
        p.x += p.vx;
        p.y += p.vy;
        if (p.y < -8) {
          p.y = canvas.height + 8;
          p.x = Math.random() * canvas.width;
        }
        if (p.x < -8) p.x = canvas.width + 8;
        if (p.x > canvas.width + 8) p.x = -8;

        ctx.beginPath();
        ctx.fillStyle = `rgba(${p.hue}, ${p.alpha})`;
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }
      rafId = requestAnimationFrame(tick);
    }

    function syncAnimation() {
      if (motionQuery.matches || document.hidden) {
        if (rafId) {
          cancelAnimationFrame(rafId);
          rafId = null;
        }
        drawStaticFrame();
      } else if (!rafId) {
        rafId = requestAnimationFrame(tick);
      }
    }

    motionQuery.addEventListener("change", syncAnimation);
    document.addEventListener("visibilitychange", syncAnimation);
    syncAnimation();
  }

  // Titlebar window actions
  els.btnMin?.addEventListener("click", () => {
    appWindow?.minimize?.();
  });

  els.btnClose?.addEventListener("click", () => {
    if (isInstalling) {
      flashCloseBlockedHint();
      return;
    }
    appWindow?.close?.();
  });

  els.btnFinishClose?.addEventListener("click", () => {
    appWindow?.close?.();
  });

  window.addEventListener("beforeunload", (e) => {
    if (isInstalling) {
      e.preventDefault();
      e.returnValue = "";
    }
  });

  // Browse install directory
  els.btnBrowse?.addEventListener("click", async () => {
    if (!tauriDialog?.open) return;
    try {
      const selected = await tauriDialog.open({
        directory: true,
        multiple: false,
        defaultPath: els.installPath?.value || undefined,
        title: "Выберите папку установки Void Launcher",
      });
      if (typeof selected === "string" && selected.trim() && els.installPath) {
        const normalized = selected.endsWith("VoidLauncher")
          ? selected
          : `${selected.replace(/[\\/]+$/, "")}\\VoidLauncher`;
        els.installPath.value = normalized;
      }
    } catch (_) {
      // Dialog cancelled
    }
  });

  // Start installation
  els.btnInstall?.addEventListener("click", async () => {
    if (isInstalling) return;
    const installDir = els.installPath?.value?.trim() || "";
    if (!installDir) {
      els.installPath?.focus();
      return;
    }

    els.btnRetryBack?.classList.add("hidden");
    els.stageSpinner?.classList.remove("stopped");
    updateProgressUi({
      percent: 4,
      stage_key: "files",
      stage_label: "Подготовка к установке…",
      detail: `Каталог: ${installDir}`,
    });

    setInstallingLock(true);
    setScreen("installing");

    if (!tauriCore?.invoke) {
      setInstallingLock(false);
      return;
    }

    try {
      const result = await tauriCore.invoke("run_installation", {
        options: {
          install_dir: installDir,
          create_desktop_shortcut: Boolean(els.chkDesktop?.checked),
          create_start_menu_shortcut: Boolean(els.chkStartMenu?.checked),
        },
      });

      installedExePath = result.executable_path || "";
      if (els.doneInstallPath) {
        els.doneInstallPath.textContent = result.install_dir || installDir;
      }
      if (els.doneShortcutsSummary) {
        els.doneShortcutsSummary.innerHTML = "";
        const chips = [];
        if (result.registered_in_windows) {
          chips.push("✓ Зарегистрировано в приложениях Windows");
        }
        for (const sc of result.shortcuts_created || []) {
          chips.push(`✓ Ярлык: ${sc}`);
        }
        if (chips.length === 0) {
          chips.push("✓ Файлы лаунчера успешно распакованы");
        }
        for (const text of chips) {
          const span = document.createElement("span");
          span.className = "summary-chip";
          span.textContent = text;
          els.doneShortcutsSummary.appendChild(span);
        }
      }

      setInstallingLock(false);
      setScreen("done");
    } catch (err) {
      setInstallingLock(false);
      els.stageSpinner?.classList.add("stopped");
      if (els.progressStage) els.progressStage.textContent = "Ошибка установки";
      if (els.progressDetail) {
        els.progressDetail.textContent = String(err);
        els.progressDetail.classList.add("error-text");
      }
      els.btnRetryBack?.classList.remove("hidden");
    }
  });

  els.btnRetryBack?.addEventListener("click", () => {
    setScreen("setup");
  });

  els.btnLaunch?.addEventListener("click", async () => {
    if (!tauriCore?.invoke || !installedExePath) {
      appWindow?.close?.();
      return;
    }
    try {
      await tauriCore.invoke("launch_installed_app", {
        executablePath: installedExePath,
      });
    } catch (err) {
      if (els.doneInstallPath) {
        els.doneInstallPath.textContent = `Ошибка запуска: ${err}`;
      }
    }
  });

  async function initTauriBridge() {
    if (tauriEvent?.listen) {
      await tauriEvent.listen("install-progress", (event) => {
        if (event?.payload) updateProgressUi(event.payload);
      });
      await tauriEvent.listen("install-close-blocked", () => {
        flashCloseBlockedHint();
      });
    }

    if (tauriCore?.invoke) {
      try {
        const meta = await tauriCore.invoke("get_installer_meta");
        if (els.releaseVersion && meta.version) {
          els.releaseVersion.textContent = `v${meta.version}`;
        }
        if (els.installPath && meta.default_install_dir) {
          els.installPath.value = meta.default_install_dir;
        }
      } catch (_) {
        // Fallback defaults already in DOM
      }
    }
  }

  // Standalone browser preview mode (?preview=1|2|3) for 680x440 layout verification
  function initPreviewModeIfRequested() {
    const params = new URLSearchParams(window.location.search);
    const preview = params.get("preview");
    if (!preview) return;

    if (preview === "1") {
      setScreen("setup");
      if (els.installPath) {
        els.installPath.value = "C:\\Users\\Player\\AppData\\Local\\VoidLauncher";
      }
    } else if (preview === "2") {
      setInstallingLock(true);
      setScreen("installing");
      updateProgressUi({
        percent: 64,
        stage_key: "registry",
        stage_label: "Регистрация в системе…",
        detail: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VoidLauncher",
      });
    } else if (preview === "3") {
      setInstallingLock(false);
      setScreen("done");
      if (els.doneInstallPath) {
        els.doneInstallPath.textContent = "C:\\Users\\Player\\AppData\\Local\\VoidLauncher";
      }
    }

    requestAnimationFrame(() => {
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const activeScreen = document.querySelector(".screen.active");
      const clipped = [];
      if (activeScreen) {
        const nodes = activeScreen.querySelectorAll("button, input, .glass-card, .hero-row, .footer-bar");
        for (const n of nodes) {
          if (n.classList.contains("hidden")) continue;
          const r = n.getBoundingClientRect();
          if (r.width === 0 && r.height === 0) continue;
          if (r.left < -1 || r.top < -1 || r.right > vw + 1 || r.bottom > vh + 1) {
            clipped.push({
              id: n.id || n.className,
              rect: [Math.round(r.left), Math.round(r.top), Math.round(r.right), Math.round(r.bottom)],
            });
          }
        }
      }
      document.body.dataset.layoutAudit = JSON.stringify({
        preview,
        viewport: [vw, vh],
        scrollWidth: document.documentElement.scrollWidth,
        scrollHeight: document.documentElement.scrollHeight,
        horizontalOverflow: document.documentElement.scrollWidth > vw,
        verticalOverflow: document.documentElement.scrollHeight > vh,
        clipped,
      });
    });
  }

  initParticles();
  initTauriBridge();
  initPreviewModeIfRequested();
})();
