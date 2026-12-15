(() => {
  "use strict";

  const tauriCore = window.__TAURI__?.core;
  const tauriEvent = window.__TAURI__?.event;
  const tauriWindowApi = window.__TAURI__?.window;
  const appWindow = tauriWindowApi?.getCurrentWindow ? tauriWindowApi.getCurrentWindow() : null;

  let isUninstalling = false;
  let detectedInstallDir = "";

  const screens = {
    confirm: document.getElementById("screen-confirm"),
    uninstalling: document.getElementById("screen-uninstalling"),
    done: document.getElementById("screen-done"),
  };

  const els = {
    releaseVersion: document.getElementById("release-version"),
    installPathDisplay: document.getElementById("install-path-display"),
    userDataHint: document.getElementById("user-data-hint"),
    chkShortcuts: document.getElementById("chk-shortcuts"),
    chkUserData: document.getElementById("chk-user-data"),
    btnCancel: document.getElementById("btn-cancel"),
    btnUninstall: document.getElementById("btn-uninstall"),
    btnMin: document.getElementById("btn-minimize"),
    btnClose: document.getElementById("btn-close"),
    lockHint: document.getElementById("uninstall-lock-hint"),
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
    doneSummaryChips: document.getElementById("done-summary-chips"),
    btnFinishClose: document.getElementById("btn-finish-close"),
  };

  function setScreen(name) {
    for (const [key, node] of Object.entries(screens)) {
      if (node) node.classList.toggle("active", key === name);
    }
  }

  function setUninstallingLock(locked) {
    isUninstalling = locked;
    if (els.btnClose) {
      els.btnClose.disabled = locked;
      els.btnClose.title = locked ? "Дождитесь завершения удаления" : "Закрыть";
    }
  }

  function flashCloseBlockedHint() {
    if (!els.lockHint) return;
    els.lockHint.textContent = "Дождитесь завершения удаления";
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

  // Reliable cross-platform window dragging for WebView2 & WebKitGTK
  const DRAG_INTERACTIVE = 'button, input, select, textarea, a, [data-tauri-drag-region="false"]';
  document.addEventListener(
    "mousedown",
    (e) => {
      if (e.button !== 0 || e.detail !== 1) return;
      if (!(e.target instanceof Element)) return;
      if (e.target.closest(DRAG_INTERACTIVE)) return;
      const host = e.target.closest("[data-tauri-drag-region]");
      if (!host || host.getAttribute("data-tauri-drag-region") === "false") return;
      e.preventDefault();
      e.stopImmediatePropagation();
      appWindow?.startDragging?.().catch?.(() => {});
    },
    true
  );

  document.querySelectorAll('[data-tauri-drag-region="false"]').forEach((el) => {
    el.addEventListener("mousedown", (e) => e.stopPropagation());
  });

  // Drifting background particles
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
        if (rafId !== null) {
          cancelAnimationFrame(rafId);
          rafId = null;
        }
        drawStaticFrame();
      } else if (rafId === null) {
        rafId = requestAnimationFrame(tick);
      }
    }

    motionQuery.addEventListener("change", syncAnimation);
    document.addEventListener("visibilitychange", syncAnimation);
    syncAnimation();
  }

  // Window controls
  els.btnMin?.addEventListener("click", () => {
    appWindow?.minimize?.();
  });

  els.btnCancel?.addEventListener("click", () => {
    appWindow?.close?.();
  });

  els.btnClose?.addEventListener("click", () => {
    if (isUninstalling) {
      flashCloseBlockedHint();
      return;
    }
    appWindow?.close?.();
  });

  els.btnFinishClose?.addEventListener("click", async () => {
    if (tauriCore?.invoke) {
      try {
        await tauriCore.invoke("finish_and_close");
        return;
      } catch (_) {}
    }
    appWindow?.close?.();
  });

  window.addEventListener("beforeunload", (e) => {
    if (isUninstalling) {
      e.preventDefault();
      e.returnValue = "";
    }
  });

  // Start uninstallation
  els.btnUninstall?.addEventListener("click", async () => {
    if (isUninstalling) return;

    els.btnRetryBack?.classList.add("hidden");
    els.stageSpinner?.classList.remove("stopped");
    updateProgressUi({
      percent: 6,
      stage_key: "files",
      stage_label: "Подготовка к удалению…",
      detail: detectedInstallDir ? `Каталог: ${detectedInstallDir}` : "Поиск файлов программы…",
    });

    setUninstallingLock(true);
    setScreen("uninstalling");

    if (!tauriCore?.invoke) {
      setUninstallingLock(false);
      return;
    }

    try {
      const result = await tauriCore.invoke("run_uninstall", {
        options: {
          remove_shortcuts: Boolean(els.chkShortcuts?.checked),
          remove_user_data: Boolean(els.chkUserData?.checked),
        },
      });

      if (els.doneInstallPath) {
        els.doneInstallPath.textContent = result.install_dir || detectedInstallDir;
      }

      if (els.doneSummaryChips) {
        els.doneSummaryChips.innerHTML = "";
        const chips = [];
        if (result.files_removed) {
          chips.push({ text: "✓ Файлы программы удалены", muted: false });
        }
        if (result.registry_cleaned) {
          chips.push({ text: "✓ Реестр Windows очищен", muted: false });
        }
        if (result.shortcuts_removed && result.shortcuts_removed.length > 0) {
          for (const sc of result.shortcuts_removed) {
            chips.push({ text: `✓ Удалён ярлык: ${sc}`, muted: false });
          }
        } else if (els.chkShortcuts?.checked) {
          chips.push({ text: "✓ Ярлыки проверены", muted: false });
        }
        if (result.user_data_removed) {
          chips.push({ text: "✓ Данные пользователя и сборки удалены", muted: false });
        } else {
          chips.push({ text: "• Данные пользователя и сборки сохранены", muted: true });
        }

        for (const chip of chips) {
          const span = document.createElement("span");
          span.className = "summary-chip" + (chip.muted ? " summary-chip-muted" : "");
          span.textContent = chip.text;
          els.doneSummaryChips.appendChild(span);
        }
      }

      setUninstallingLock(false);
      setScreen("done");
    } catch (err) {
      setUninstallingLock(false);
      els.stageSpinner?.classList.add("stopped");
      if (els.progressStage) els.progressStage.textContent = "Ошибка удаления";
      if (els.progressDetail) {
        els.progressDetail.textContent = String(err);
        els.progressDetail.classList.add("error-text");
      }
      els.btnRetryBack?.classList.remove("hidden");
    }
  });

  els.btnRetryBack?.addEventListener("click", () => {
    setScreen("confirm");
  });

  async function initTauriBridge() {
    if (tauriEvent?.listen) {
      await tauriEvent.listen("uninstall-progress", (event) => {
        if (event?.payload) updateProgressUi(event.payload);
      });
      await tauriEvent.listen("uninstall-close-blocked", () => {
        flashCloseBlockedHint();
      });
    }

    if (tauriCore?.invoke) {
      try {
        const meta = await tauriCore.invoke("get_uninstaller_meta");
        if (els.releaseVersion && meta.version) {
          els.releaseVersion.textContent = `v${meta.version}`;
        }
        if (meta.install_dir) {
          detectedInstallDir = meta.install_dir;
          if (els.installPathDisplay) {
            els.installPathDisplay.textContent = meta.install_dir;
            els.installPathDisplay.title = meta.install_dir;
          }
        }
        if (els.userDataHint && meta.user_data_dir) {
          els.userDataHint.textContent = meta.user_data_dir;
          els.userDataHint.title = meta.user_data_dir;
        }
      } catch (_) {
        // Fallback defaults already in DOM
      }
    }
  }

  initParticles();
  initTauriBridge();
})();
