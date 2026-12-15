function syncBrandLogoForTheme(themeId) {
  const isBlossom = themeId === "bento-studio";
  const targetSrc = isBlossom ? "assets/logo-blossom.svg" : "assets/logo.svg";
  document.querySelectorAll(".brand-logo-img").forEach((img) => {
    if (!img.getAttribute("src") || img.getAttribute("src") !== targetSrc) {
      img.setAttribute("src", targetSrc);
    }
    img.onerror = () => {
      if (img.getAttribute("src") !== "assets/logo.svg") {
        img.setAttribute("src", "assets/logo.svg");
      }
    };
  });
}

function updateResponsiveViewportScale() {
  const rootEl = document.documentElement;
  rootEl.style.zoom = "";
  rootEl.style.setProperty("--real-vh", "100vh");
  rootEl.style.setProperty("--real-vw", "100vw");
}
updateResponsiveViewportScale();

function showToast(message, type = "info", durationMs = 4200) {
  const container = document.getElementById("toast-container");
  if (!container) return;
  const text = String(message || "").trim();
  if (!text) return;

  const toast = document.createElement("div");
  toast.className = `toast-item toast-${type}`;

  const msgEl = document.createElement("span");
  msgEl.style.flex = "1";
  msgEl.textContent = text;

  const closeBtn = document.createElement("button");
  closeBtn.type = "button";
  closeBtn.className = "toast-close";
  closeBtn.textContent = "✕";
  closeBtn.onclick = () => toast.remove();

  toast.appendChild(msgEl);
  toast.appendChild(closeBtn);
  container.appendChild(toast);

  if (durationMs > 0) {
    setTimeout(() => {
      if (toast.isConnected) toast.remove();
    }, durationMs);
  }
}

function askConfirm(title, message, okLabel = "Подтвердить", danger = true) {
  return new Promise((resolve) => {
    const modal = document.getElementById("confirm-action-modal");
    const titleEl = document.getElementById("confirm-action-title");
    const textEl = document.getElementById("confirm-action-text");
    const okBtn = document.getElementById("confirm-action-ok");
    const cancelBtn = document.getElementById("confirm-action-cancel");

    titleEl.textContent = title;
    titleEl.style.color = danger ? "#e25b7e" : "var(--accent-deep)";
    textEl.textContent = message;
    okBtn.textContent = okLabel;
    okBtn.className = danger ? "btn-danger" : "btn-primary";

    const cleanup = (result) => {
      modal.classList.remove("open");
      okBtn.onclick = null;
      cancelBtn.onclick = null;
      resolve(result);
    };

    okBtn.onclick = () => cleanup(true);
    cancelBtn.onclick = () => cleanup(false);
    modal.classList.add("open");
  });
}

function buildEntryIconEl(iconUrl, category) {
  const wrap = document.createElement("div");
  wrap.className = "mod-entry-icon";
  const fallbackKey = category === "shader" ? "sparkles"
    : category === "resourcepack" ? "palette"
    : category === "world" ? "globe" : "puzzle";
  const renderFallback = () => {
    wrap.innerHTML = typeof voidSvg === "function" ? voidSvg(fallbackKey) : "🧩";
  };
  if (iconUrl) {
    const img = document.createElement("img");
    img.src = iconUrl;
    img.alt = "";
    img.loading = "lazy";
    img.onerror = renderFallback;
    wrap.appendChild(img);
  } else {
    renderFallback();
  }
  return wrap;
}

const VOID_ICONS = {
  palette: `<svg class="vb-ico" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>`,
  globe: `<svg class="vb-ico" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>`,
  sparkles: `<svg class="vb-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"/></svg>`,
  puzzle: `<svg class="vb-ico" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19.439 7.85c-.049.322.059.648.289.878l1.568 1.568c.47.47.706 1.087.706 1.704s-.235 1.233-.706 1.704l-1.611 1.611a.98.98 0 0 1-.837.276c-.47-.07-.802-.48-.968-.925a2.501 2.501 0 1 0-3.214 3.214c.446.166.855.497.925.968a.979.979 0 0 1-.276.837l-1.61 1.61a2.404 2.404 0 0 1-1.705.707 2.402 2.402 0 0 1-1.704-.706l-1.568-1.568a1.026 1.026 0 0 0-.877-.29c-.493.074-.84.504-1.02.968a2.5 2.5 0 1 1-3.237-3.237c.464-.18.894-.527.967-1.02a1.026 1.026 0 0 0-.289-.877l-1.568-1.568A2.402 2.402 0 0 1 1.998 12c0-.617.236-1.234.706-1.704L4.23 8.77c.24-.24.581-.353.917-.303.515.077.877.528 1.073 1.01a2.5 2.5 0 1 0 3.259-3.259c-.482-.196-.933-.558-1.01-1.073-.05-.336.062-.676.303-.917l1.525-1.525A2.402 2.402 0 0 1 12 1.998c.617 0 1.234.236 1.704.706l1.568 1.568c.23.23.556.338.877.29.493-.074.84-.504 1.02-.968a2.5 2.5 0 1 1 3.237 3.237c-.464.18-.894.527-.967 1.02Z"/></svg>`,
  cube: `<svg class="vb-ico" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><polyline points="3.29 7 12 12 20.71 7"/><line x1="12" y1="22" x2="12" y2="12"/></svg>`,
  layers: `<svg class="vb-ico" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>`,
  play: `<svg class="vb-ico" width="15" height="15" viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="6 4 20 12 6 20 6 4"/></svg>`,
  stop: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="currentColor" stroke="none"><rect x="5" y="5" width="14" height="14" rx="2"/></svg>`,
  close: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>`,
  copy: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>`,
  trash: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>`,
  shield: `<svg class="vb-ico" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>`,
  gamepad: `<svg class="vb-ico" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" y1="12" x2="10" y2="12"/><line x1="8" y1="10" x2="8" y2="14"/><line x1="15" y1="13" x2="15.01" y2="13"/><line x1="18" y1="11" x2="18.01" y2="11"/><rect x="2" y="6" width="20" height="12" rx="4"/></svg>`,
  refresh: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>`,
  folder: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>`,
  download: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>`,
  external: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/><polyline points="15 3 21 3 21 9"/><line x1="10" y1="14" x2="21" y2="3"/></svg>`,
  chevronDown: `<svg class="vb-ico conflict-chevron" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
  check: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>`,
  fileText: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" y1="13" x2="8" y2="13"/><line x1="16" y1="17" x2="8" y2="17"/></svg>`,
  tag: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z"/><line x1="7" y1="7" x2="7.01" y2="7"/></svg>`,
  link: `<svg class="vb-ico" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>`,
  voidMark: `<img src="assets/logo.svg" class="brand-logo-img" alt="Void">`,
};

function syncSlidingIndicator(containerEl, activeEl, indicatorEl) {
  if (!containerEl || !indicatorEl) return;
  if (!activeEl || !activeEl.offsetWidth || !activeEl.offsetHeight) {
    indicatorEl.classList.remove("ready");
    return;
  }
  const cRect = containerEl.getBoundingClientRect();
  const aRect = activeEl.getBoundingClientRect();
  const x = aRect.left - cRect.left + (containerEl.scrollLeft || 0);
  const y = aRect.top - cRect.top + (containerEl.scrollTop || 0);
  indicatorEl.style.width = `${aRect.width}px`;
  indicatorEl.style.height = `${aRect.height}px`;
  indicatorEl.style.transform = `translate3d(${x}px, ${y}px, 0)`;
  indicatorEl.classList.add("ready");
}

function renderSkeletonList(container, count = 5) {
  if (!container) return;
  container.innerHTML = "";
  for (let i = 0; i < count; i++) {
    const card = document.createElement("div");
    card.className = "ui-skeleton-card";
    card.innerHTML = `
      <div class="ui-skeleton-avatar"></div>
      <div class="ui-skeleton-lines">
        <div class="ui-skeleton-line" style="width:${62 + (i % 3) * 12}%;"></div>
        <div class="ui-skeleton-line" style="width:${38 + (i % 2) * 16}%; opacity:0.7;"></div>
      </div>
    `;
    container.appendChild(card);
  }
}

function createEmptyStateCard(text, btnLabel = null, onAction = null) {
  const el = document.createElement("div");
  el.className = "ui-empty-card";
  const msg = document.createElement("div");
  msg.textContent = text;
  el.appendChild(msg);
  if (btnLabel && onAction) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn-soft";
    btn.textContent = btnLabel;
    btn.onclick = onAction;
    el.appendChild(btn);
  }
  return el;
}

function createErrorStateCard(text, onRetry = null) {
  const el = document.createElement("div");
  el.className = "ui-error-card";
  const msg = document.createElement("div");
  msg.style.fontWeight = "700";
  msg.textContent = text;
  el.appendChild(msg);
  if (onRetry) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn-soft";
    btn.innerHTML = `${voidSvg("refresh")}<span>Повторить</span>`;
    btn.onclick = onRetry;
    el.appendChild(btn);
  }
  return el;
}

function drawDefaultPixelHead(ctx, size) {
  ctx.fillStyle = "#c99573";
  ctx.fillRect(0, 0, size, size);
  ctx.fillStyle = "#3f2819";
  ctx.fillRect(0, 0, size, Math.round(size * 0.28));
  ctx.fillRect(0, 0, Math.round(size * 0.14), Math.round(size * 0.42));
  ctx.fillRect(Math.round(size * 0.86), 0, Math.round(size * 0.14), Math.round(size * 0.42));
  const eyeY = Math.round(size * 0.46);
  const eyeW = Math.max(2, Math.round(size * 0.13));
  const eyeH = Math.max(2, Math.round(size * 0.13));
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(Math.round(size * 0.18), eyeY, eyeW * 2, eyeH);
  ctx.fillRect(Math.round(size * 0.56), eyeY, eyeW * 2, eyeH);
  ctx.fillStyle = "#4b38b3";
  ctx.fillRect(Math.round(size * 0.25), eyeY, eyeW, eyeH);
  ctx.fillRect(Math.round(size * 0.62), eyeY, eyeW, eyeH);
  ctx.fillStyle = "#8a533c";
  ctx.fillRect(Math.round(size * 0.36), Math.round(size * 0.72), Math.round(size * 0.28), Math.max(2, Math.round(size * 0.12)));
}

const resolvedSkinCache = new Map();
let activeSkinLoadSeq = 0;

function invalidateAccountSkinCache(accountId) {
  for (const key of Array.from(resolvedSkinCache.keys())) {
    if (key.startsWith(`${accountId}|`)) resolvedSkinCache.delete(key);
  }
}

async function resolveAccountSkinDataUrl(acc, { force = false } = {}) {
  if (!acc) return null;
  if (acc.skin_url && acc.skin_url.startsWith("data:image/")) {
    return acc.skin_url;
  }
  const needsBackendFetch =
    acc.account_type === "elyby" ||
    Boolean(acc.skin_url && /^https?:\/\//i.test(acc.skin_url));
  if (!needsBackendFetch) return acc.skin_url || null;

  const cacheKey = `${acc.id}|${acc.skin_url || ""}`;
  if (!force && resolvedSkinCache.has(cacheKey)) {
    return resolvedSkinCache.get(cacheKey);
  }

  try {
    const dataUrl = await invoke("fetch_account_skin_data_url_cmd", { accountId: acc.id });
    const finalUrl = dataUrl || acc.skin_url || null;
    resolvedSkinCache.set(cacheKey, finalUrl);
    return finalUrl;
  } catch (e) {
    return acc.skin_url || null;
  }
}

function drawSkinHeadOnCanvas(cvs, url) {
  if (!cvs || !url) return;
  const ctx = cvs.getContext("2d");
  const size = cvs.width || 34;
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.onload = () => {
    ctx.clearRect(0, 0, size, size);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(img, 8, 8, 8, 8, 0, 0, size, size);
    ctx.drawImage(img, 40, 8, 8, 8, 0, 0, size, size);
  };
  img.src = url;
}

function createPixelHeadAvatar(skinUrl, size = 34, account = null) {
  const cvs = document.createElement("canvas");
  cvs.width = size;
  cvs.height = size;
  cvs.style.width = `${size}px`;
  cvs.style.height = `${size}px`;
  cvs.className = "avatar-head-canvas";
  const ctx = cvs.getContext("2d");
  ctx.imageSmoothingEnabled = false;
  drawDefaultPixelHead(ctx, size);

  if (skinUrl && skinUrl.startsWith("data:image/")) {
    drawSkinHeadOnCanvas(cvs, skinUrl);
  } else if (account && (account.account_type === "elyby" || (skinUrl && /^https?:\/\//i.test(skinUrl)))) {
    resolveAccountSkinDataUrl(account).then((resolved) => {
      if (resolved && cvs.isConnected) drawSkinHeadOnCanvas(cvs, resolved);
    });
  } else if (skinUrl) {
    drawSkinHeadOnCanvas(cvs, skinUrl);
  }
  return cvs;
}

function voidSvg(name) {
  return VOID_ICONS[name] || VOID_ICONS.voidMark;
}

function setBtnIco(el, iconName, label) {
  if (!el) return;
  if (!iconName) {
    el.textContent = label;
    return;
  }
  el.innerHTML = `${voidSvg(iconName)}<span>${label}</span>`;
}

function profileIcoSvg(iconKey) {
  if (iconKey === "cube") return voidSvg("cube");
  if (iconKey === "layers") return voidSvg("layers");
  return voidSvg("voidMark");
}

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;
const open = window.__TAURI__.dialog ? window.__TAURI__.dialog.open : null;
const saveDialog = window.__TAURI__.dialog ? window.__TAURI__.dialog.save : null;

let appState = null;
let skinTexture = null;
let inspectedDetails = null;
let inspectedConflicts = [];
let inspectedBackups = [];
let inspectorCategory = "mod";
let pendingDeleteProfileId = null;
let windowFocused = true;
let gameRunning = false;
let sakuraRafId = null;
let installedProjectIds = new Set();
let installedItemsByProject = new Map();
let skinAnimMode = "idle";
let skinModelType = "classic";
let skinShowCape = false;
let skinAnimPhase = 0;
let skinRafId = null;

// --- Управление макетами и темами ---
const THEMES = ["misty-stage", "cyber-tactical", "bento-studio", "console-deck", "misty-stage-custom"];
const THEME_LABELS = {
  "misty-stage": "Misty Stage",
  "cyber-tactical": "CyberNoir HUD",
  "bento-studio": "Void Bento",
  "console-deck": "Console Deck",
  "misty-stage-custom": "Misty Stage Custom",
};

let currentTheme = document.documentElement.dataset.theme || "misty-stage";

function applyTheme(themeId) {
  syncBrandLogoForTheme(themeId);
  if (!THEMES.includes(themeId)) themeId = "misty-stage";
  currentTheme = themeId;
  document.documentElement.dataset.theme = themeId;
  try {
    localStorage.setItem("vb_layout_theme", themeId);
  } catch (e) {}

  document.querySelectorAll(".theme-option").forEach((card) => {
    card.classList.toggle("active", card.dataset.themeId === themeId);
  });

  const cycleBtn = document.getElementById("btn-cycle-theme");
  if (cycleBtn) {
    setBtnIco(cycleBtn, "palette", THEME_LABELS[themeId]);
  }

  if (typeof window.__syncMistyCustomTheme === "function") {
    window.__syncMistyCustomTheme();
  }

  if (appState?.active_profile_id) {
    const activeProf = appState.profiles?.find((p) => p.id === appState.active_profile_id);
    if (activeProf && typeof telemetryCache !== "undefined" && telemetryCache.has(activeProf.id)) {
      const updKey = `${activeProf.id}:${activeProf.modrinth_version_id || ""}`;
      renderTelemetryUi(activeProf, telemetryCache.get(activeProf.id), updateStatusCache.get(updKey) || null);
    }
  }

  rebuildParticleSprite();
  if (typeof syncSakuraThemeState === "function") {
    syncSakuraThemeState();
  }
  drawSkinModel();
  requestAnimationFrame(() => {
    const navList = document.getElementById("main-nav-list");
    const activeNav = navList?.querySelector(".nav-item.active");
    syncSlidingIndicator(navList, activeNav, document.getElementById("main-nav-indicator"));
  });
}

document.querySelectorAll(".theme-option").forEach((card) => {
  card.onclick = () => applyTheme(card.dataset.themeId);
});

if (document.getElementById("btn-cycle-theme")) document.getElementById("btn-cycle-theme").onclick = () => {
  const nextIdx = (THEMES.indexOf(currentTheme) + 1) % THEMES.length;
  applyTheme(THEMES[nextIdx]);
};

// --- Управление окном ---
const appWindow = getCurrentWindow();
document.getElementById("btn-min").onclick = () => appWindow.minimize();
document.getElementById("btn-max").onclick = () => appWindow.toggleMaximize();
document.getElementById("btn-close").onclick = () => appWindow.close();

const DRAG_INTERACTIVE_SELECTOR =
  'button, input, select, textarea, a, [data-tauri-drag-region="false"]';

function isWindowDragTarget(target) {
  if (!(target instanceof Element)) return false;
  if (target.closest(DRAG_INTERACTIVE_SELECTOR)) return false;
  const dragHost = target.closest("[data-tauri-drag-region]");
  return Boolean(dragHost && dragHost.getAttribute("data-tauri-drag-region") !== "false");
}

document.addEventListener(
  "mousedown",
  (e) => {
    if (e.button !== 0) return;
    if (!isWindowDragTarget(e.target)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.detail === 1) {
      window.__TAURI__.window.getCurrentWindow().startDragging().catch(() => {});
    }
  },
  true
);

document.addEventListener(
  "dblclick",
  (e) => {
    if (e.button !== 0) return;
    if (!isWindowDragTarget(e.target)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    window.__TAURI__.window.getCurrentWindow().toggleMaximize().catch(() => {});
  },
  true
);

document.querySelectorAll('[data-tauri-drag-region="false"]').forEach((el) => {
  el.addEventListener("mousedown", (e) => {
    e.stopPropagation();
  });
});

// --- Навигация ---
function switchTab(tabName) {
  document.querySelectorAll(".nav-item").forEach((b) => {
    b.classList.toggle("active", b.dataset.tab === tabName);
  });
  document.querySelectorAll(".tab-panel").forEach((p) => {
    p.classList.toggle("active", p.id === `tab-${tabName}`);
  });

  if (tabName === "home") {
    document.documentElement.classList.remove("subtab-open");
  } else {
    document.documentElement.classList.add("subtab-open");
  }

  if (tabName === "mods") {
    if (!document.getElementById("modrinth-results").children.length) {
      runModrinthSearch(false);
    }
  } else if (tabName === "settings") {
    if (typeof refreshStorageInfo === "function") refreshStorageInfo();
  }

  if (tabName === "skins") {
    if (typeof ensureSkinViewer === "function") ensureSkinViewer();
    if (typeof ensureSkinAnimRunning === "function") ensureSkinAnimRunning();
  } else if (skinRafId) {
    cancelAnimationFrame(skinRafId);
    skinRafId = null;
  }

  if (tabName === "console" && typeof rerenderConsole === "function") {
    rerenderConsole();
  }

  requestAnimationFrame(() => {
    const navList = document.getElementById("main-nav-list");
    const activeNav = navList?.querySelector(".nav-item.active");
    syncSlidingIndicator(navList, activeNav, document.getElementById("main-nav-indicator"));
  });
}

window.addEventListener("resize", () => {
  const navList = document.getElementById("main-nav-list");
  syncSlidingIndicator(navList, navList?.querySelector(".nav-item.active"), document.getElementById("main-nav-indicator"));
  const inspTabs = document.getElementById("inspector-tabs-bar");
  if (inspTabs && document.getElementById("inspector-modal")?.classList.contains("open")) {
    syncSlidingIndicator(inspTabs, inspTabs.querySelector(".insp-tab.active"), document.getElementById("insp-tab-indicator"));
  }
});

document.querySelectorAll(".nav-item").forEach((btn) => {
  btn.onclick = () => switchTab(btn.dataset.tab);
});

document.getElementById("btn-misty-back").onclick = () => switchTab("home");

// --- Адаптивный генератор частиц фона ---
const sCanvas = document.getElementById("sakura-canvas");
const sCtx = sCanvas.getContext("2d");
let petals = [];

function resizeSakura() {
  sCanvas.width = window.innerWidth;
  sCanvas.height = window.innerHeight;
}
window.addEventListener("resize", resizeSakura);
resizeSakura();

for (let i = 0; i < 30; i++) {
  petals.push({
    x: Math.random() * sCanvas.width,
    y: Math.random() * sCanvas.height,
    r: 4 + Math.random() * 5,
    vx: 0.3 + Math.random() * 0.6,
    vy: 0.4 + Math.random() * 0.9,
    rot: Math.random() * Math.PI * 2,
  });
}

const petalSprite = document.createElement("canvas");
petalSprite.width = 24;
petalSprite.height = 16;
const pCtx = petalSprite.getContext("2d");

function rebuildParticleSprite() {
  pCtx.clearRect(0, 0, 24, 16);
  if (currentTheme === "misty-stage" || currentTheme === "misty-stage-custom") {
    pCtx.fillStyle = "rgba(180, 172, 255, 0.25)";
    pCtx.beginPath();
    pCtx.arc(12, 8, 2.8, 0, Math.PI * 2);
    pCtx.fill();
  } else if (currentTheme === "cyber-tactical") {
    pCtx.fillStyle = "rgba(192, 132, 252, 0.48)";
    pCtx.fillRect(10, 6, 4, 4);
  } else if (currentTheme === "console-deck") {
    pCtx.fillStyle = "rgba(123, 227, 170, 0.32)";
    pCtx.beginPath();
    pCtx.arc(12, 8, 3.4, 0, Math.PI * 2);
    pCtx.fill();
  } else {
    pCtx.fillStyle = "rgba(240, 147, 172, 0.44)";
    pCtx.beginPath();
    pCtx.ellipse(12, 8, 10, 5.5, 0, 0, Math.PI * 2);
    pCtx.fill();
  }
}
rebuildParticleSprite();

const NO_PARTICLE_THEMES = new Set();
const reducedMotionQuery = window.matchMedia
  ? window.matchMedia("(prefers-reduced-motion: reduce)")
  : null;

function themeHasParticles(themeId) {
  if (NO_PARTICLE_THEMES.has(themeId)) return false;
  if (!sCanvas) return false;
  const style = window.getComputedStyle(sCanvas);
  return style.display !== "none" && style.visibility !== "hidden" && style.opacity !== "0";
}

function shouldAnimateSakura() {
  if (!sCanvas || !sCtx) return false;
  if (document.hidden || !windowFocused) return false;
  if (gameRunning || document.body?.classList.contains("game-running")) return false;
  if (reducedMotionQuery?.matches) return false;
  if (!themeHasParticles(currentTheme)) return false;
  return true;
}

function stopSakuraLoop() {
  if (sakuraRafId !== null) {
    cancelAnimationFrame(sakuraRafId);
    sakuraRafId = null;
  }
}

function clearSakuraCanvas() {
  if (!sCanvas || !sCtx) return;
  sCtx.setTransform(1, 0, 0, 1, 0, 0);
  sCtx.clearRect(0, 0, sCanvas.width, sCanvas.height);
}

function syncSakuraThemeState() {
  if (!themeHasParticles(currentTheme) || reducedMotionQuery?.matches) {
    stopSakuraLoop();
    clearSakuraCanvas();
  } else {
    ensureSakuraRunning();
  }
}

function animateSakura() {
  sakuraRafId = null;
  if (!shouldAnimateSakura()) {
    return;
  }
  sCtx.setTransform(1, 0, 0, 1, 0, 0);
  sCtx.clearRect(0, 0, sCanvas.width, sCanvas.height);
  const upward = currentTheme === "misty-stage" || currentTheme === "misty-stage-custom" || currentTheme === "cyber-tactical";
  for (let i = 0; i < petals.length; i++) {
    const p = petals[i];
    p.x += (upward ? p.vx * 0.32 : p.vx) + Math.sin(p.rot) * 0.25;
    p.y += upward ? -p.vy * 0.52 : p.vy;
    p.rot += 0.018;
    if (upward && p.y < -10) { p.y = sCanvas.height + 10; p.x = Math.random() * sCanvas.width; }
    if (!upward && p.y > sCanvas.height + 10) { p.y = -10; p.x = Math.random() * sCanvas.width; }
    if (p.x > sCanvas.width + 10) p.x = -10;
    if (p.x < -10) p.x = sCanvas.width + 10;
    const c = Math.cos(p.rot) * (p.r / 10);
    const s = Math.sin(p.rot) * (p.r / 10);
    sCtx.setTransform(c, s, -s, c, p.x, p.y);
    sCtx.drawImage(petalSprite, -12, -8);
  }
  sakuraRafId = requestAnimationFrame(animateSakura);
}

function ensureSakuraRunning() {
  if (!shouldAnimateSakura()) {
    stopSakuraLoop();
    return;
  }
  if (sakuraRafId === null) {
    sakuraRafId = requestAnimationFrame(animateSakura);
  }
}

function stopSkinAnimLoop() {
  if (skinRafId !== null) {
    cancelAnimationFrame(skinRafId);
    skinRafId = null;
  }
}

window.addEventListener("blur", () => {
  windowFocused = false;
  stopSakuraLoop();
});
window.addEventListener("focus", () => {
  windowFocused = true;
  ensureSakuraRunning();
});
document.addEventListener("visibilitychange", () => {
  if (document.hidden) {
    stopSakuraLoop();
    stopSkinAnimLoop();
  } else {
    ensureSakuraRunning();
    if (typeof ensureSkinAnimRunning === "function") ensureSkinAnimRunning();
  }
});
if (reducedMotionQuery?.addEventListener) {
  reducedMotionQuery.addEventListener("change", syncSakuraThemeState);
}
ensureSakuraRunning();

// --- 3D-просмотрщик скина (ленивая инициализация WebGL только при открытии вкладки) и пиксельный аватар ---
const skinCanvas = document.getElementById("skin-canvas");
let skinViewer = null;

function ensureSkinViewer() {
  if (!skinViewer && skinCanvas && window.VoidSkin3D) {
    skinViewer = new window.VoidSkin3D(skinCanvas);
    if (skinTexture) {
      skinViewer.setSkinImage(skinTexture);
    }
    skinViewer.render({
      animMode: skinAnimMode,
      phase: skinAnimPhase,
      modelType: skinModelType,
      showCape: skinShowCape,
      theme: currentTheme,
    });
  }
  return skinViewer;
}

function renderSidebarHeadAvatar(img) {
  const box = document.getElementById("sidebar-avatar");
  if (!box) return;
  if (!img) return;
  const cvs = document.createElement("canvas");
  cvs.width = 32;
  cvs.height = 32;
  cvs.className = "avatar-head-canvas";
  const ctx = cvs.getContext("2d");
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 32, 32);
  ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 32, 32);
  box.innerHTML = "";
  box.appendChild(cvs);
}

function loadSkinImage(url) {
  if (!url) {
    skinTexture = null;
    if (skinViewer) skinViewer.setSkinImage(null);
    return;
  }
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.onload = () => {
    skinTexture = img;
    renderSidebarHeadAvatar(img);
    if (skinViewer) skinViewer.setSkinImage(img);
  };
  img.onerror = () => {
    skinTexture = null;
    if (skinViewer) skinViewer.setSkinImage(null);
  };
  img.src = url;
}

async function loadSkinImageForAccount(acc) {
  const seq = ++activeSkinLoadSeq;
  if (!acc) {
    loadSkinImage(null);
    return;
  }
  const resolved = await resolveAccountSkinDataUrl(acc);
  if (seq !== activeSkinLoadSeq) return;
  loadSkinImage(resolved);
}

function drawSkinModel() {
  const tabSkins = document.getElementById("tab-skins");
  if (!tabSkins || !tabSkins.classList.contains("active")) return;
  const viewer = ensureSkinViewer();
  if (!viewer) return;
  viewer.render({
    animMode: skinAnimMode,
    phase: skinAnimPhase,
    modelType: skinModelType,
    showCape: skinShowCape,
    theme: currentTheme,
  });
}

function ensureSkinAnimRunning() {
  if (skinRafId || gameRunning || document.hidden) return;
  if (reducedMotionQuery?.matches) return;
  const tab = document.getElementById("tab-skins");
  if (!tab || !tab.classList.contains("active")) return;
  const tick = () => {
    if (gameRunning || document.hidden || !document.getElementById("tab-skins")?.classList.contains("active")) {
      skinRafId = null;
      return;
    }
    const speed = skinAnimMode === "run" ? 0.14 : skinAnimMode === "walk" ? 0.08 : 0.03;
    skinAnimPhase += speed;
    drawSkinModel();
    skinRafId = requestAnimationFrame(tick);
  };
  skinRafId = requestAnimationFrame(tick);
}

document.querySelectorAll("[data-skin-anim]").forEach((btn) => {
  btn.onclick = () => {
    skinAnimMode = btn.dataset.skinAnim || "idle";
    document.querySelectorAll("[data-skin-anim]").forEach((b) => b.classList.toggle("active-toggle-btn", b === btn));
    drawSkinModel();
    ensureSkinAnimRunning();
  };
});

document.querySelectorAll("[data-skin-model]").forEach((btn) => {
  btn.onclick = () => {
    skinModelType = btn.dataset.skinModel || "classic";
    document.querySelectorAll("[data-skin-model]").forEach((b) => b.classList.toggle("active-toggle-btn", b === btn));
    drawSkinModel();
  };
});

const capeBtn = document.getElementById("btn-toggle-cape");
if (capeBtn) {
  capeBtn.onclick = () => {
    skinShowCape = !skinShowCape;
    capeBtn.setAttribute("aria-pressed", String(skinShowCape));
    capeBtn.classList.toggle("active-toggle-btn", skinShowCape);
    capeBtn.textContent = skinShowCape ? "Вкл" : "Выкл";
    drawSkinModel();
  };
}

async function applyCustomSkinForActiveAccount({ skinPath = null, skinDataUrl = null }) {
  const activeAcc = appState?.accounts?.find((a) => a.id === appState.active_account_id) || appState?.accounts?.[0];
  if (!activeAcc) {
    showToast("Сначала выберите или добавьте аккаунт", "warn");
    return;
  }
  try {
    invalidateAccountSkinCache(activeAcc.id);
    appState = await invoke("set_account_skin_cmd", {
      accountId: activeAcc.id,
      skinPath,
      skinDataUrl,
    });
    renderState();
    renderAccountsManager();
    showToast(skinPath || skinDataUrl ? "Скин обновлён" : "Скин сброшен", "success");
  } catch (err) {
    showToast("Ошибка обновления скина: " + err, "error");
  }
}

document.getElementById("btn-upload-skin-png")?.addEventListener("click", async () => {
  if (open) {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Minecraft Skin PNG", extensions: ["png"] }],
    });
    if (selected && typeof selected === "string") {
      await applyCustomSkinForActiveAccount({ skinPath: selected });
    }
  } else {
    document.getElementById("skin-file-fallback")?.click();
  }
});

document.getElementById("skin-file-fallback")?.addEventListener("change", (e) => {
  const file = e.target.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    if (typeof reader.result === "string") {
      applyCustomSkinForActiveAccount({ skinDataUrl: reader.result });
    }
  };
  reader.readAsDataURL(file);
  e.target.value = "";
});

document.getElementById("btn-reset-skin-preview")?.addEventListener("click", () => {
  applyCustomSkinForActiveAccount({ skinPath: null, skinDataUrl: null });
});

applyTheme(currentTheme);

// --- Синхронизация кнопок Misty Stage и Spotlight ---
document.getElementById("misty-play-btn").onclick = () => {
  document.getElementById("btn-play").click();
};
document.getElementById("misty-inspect-btn").onclick = () => {
  if (appState && appState.active_profile_id) {
    openProfileInspector(appState.active_profile_id);
  }
};
document.getElementById("spotlight-play-btn").onclick = () => {
  document.getElementById("btn-play").click();
};
document.getElementById("spotlight-inspect-btn").onclick = () => {
  if (appState && appState.active_profile_id) {
    openProfileInspector(appState.active_profile_id);
  }
};
document.getElementById("misty-new-shortcut").onclick = () => document.getElementById("btn-new-profile").click();
document.getElementById("misty-mrpack-shortcut").onclick = () => document.getElementById("btn-import-mrpack").click();
document.getElementById("misty-theme-shortcut").onclick = () => {
  const nextIdx = (THEMES.indexOf(currentTheme) + 1) % THEMES.length;
  applyTheme(THEMES[nextIdx]);
};

// --- Мягкое приведение имён сборок к Title Case и живая телеметрия ---
const telemetryCache = new Map();
const updateStatusCache = new Map();
let telemetryReqSeq = 0;

function formatDisplayProfileName(name) {
  if (!name) return "";
  return String(name)
    .trim()
    .split(/\s+/)
    .map((tok) => {
      if (!tok) return tok;
      // Не трогаем токены, где уже есть заглавные буквы (NeoForge, RPG, MC, Void и т.п.)
      if (tok !== tok.toLowerCase()) return tok;
      if (/^[\p{L}]/u.test(tok)) {
        return tok.charAt(0).toUpperCase() + tok.slice(1);
      }
      return tok;
    })
    .join(" ");
}

function formatDiskBytes(bytes) {
  const b = Number(bytes || 0);
  if (b < 1024 * 1024) return `${Math.max(1, Math.round(b / 1024))} КБ`;
  if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} МБ`;
  return `${(b / (1024 * 1024 * 1024)).toFixed(2)} ГБ`;
}

function createTelemetryChip(text, variant = "", onClick = null) {
  const el = document.createElement(onClick ? "button" : "span");
  if (onClick) el.type = "button";
  el.className = "telemetry-chip" + (variant ? ` ${variant}` : "") + (onClick ? " clickable" : "");
  el.textContent = text;
  if (onClick) el.onclick = onClick;
  return el;
}

function renderTelemetryUi(profile, telemetry, updateInfo) {
  if (!profile) return;
  const globalRam = appState?.settings?.ram_mb || 4096;
  const t = telemetry || {
    profile_id: profile.id,
    mods_count: 0,
    enabled_mods_count: 0,
    shaders_count: 0,
    resourcepacks_count: 0,
    worlds_count: 0,
    disk_size_bytes: 0,
    java_major: 21,
    java_ready: true,
    java_source: "Проверка...",
    ram_mb: profile.instance_settings?.ram_mb || globalRam,
    ram_is_custom: Boolean(profile.instance_settings?.ram_mb),
    conflicts_count: 0,
    has_conflict_errors: false,
    latest_screenshot_data_url: null,
  };

  // 1. Виджет телеметрии в боковом меню
  const sbDot = document.getElementById("sidebar-java-dot");
  const sbJava = document.getElementById("sidebar-java-status");
  const sbRam = document.getElementById("sidebar-ram-status");
  const sbContent = document.getElementById("sidebar-content-status");
  if (sbDot) {
    sbDot.className = "telemetry-dot " + (t.java_ready ? "ready" : "warn");
  }
  if (sbJava) sbJava.textContent = `Java ${t.java_major} • ${t.java_source}`;
  if (sbRam) sbRam.textContent = `RAM ${t.ram_mb} МБ${t.ram_is_custom ? " (сборка)" : ""}`;
  if (sbContent) {
    sbContent.textContent = telemetry
      ? `${t.mods_count} модов • ${t.shaders_count} шейд. • ${formatDiskBytes(t.disk_size_bytes)}`
      : "Замер диска и модов...";
  }

  // 2. Шапка Spotlight
  const spotEl = document.getElementById("home-spotlight");
  const spotBackdrop = document.getElementById("spotlight-backdrop");
  const spotMc = document.getElementById("spotlight-mc-chip");
  const spotLoader = document.getElementById("spotlight-loader-chip");
  const spotMr = document.getElementById("spotlight-modrinth-chip");
  const spotStatus = document.getElementById("spotlight-status-chip");

  if (spotMc) spotMc.textContent = `MC ${profile.mc_version}`;
  if (spotLoader) spotLoader.textContent = profile.loader.toUpperCase();
  if (spotMr) {
    spotMr.style.display = profile.modrinth_project_id ? "inline-flex" : "none";
    spotMr.textContent = profile.modrinth_version_number
      ? `Modrinth v${profile.modrinth_version_number}`
      : "Modrinth";
  }

  const isMistyTheme = currentTheme === "misty-stage" || currentTheme === "misty-stage-custom";

  if (spotBackdrop && spotEl) {
    if (!isMistyTheme && t.latest_screenshot_data_url) {
      spotBackdrop.style.backgroundImage = `url("${t.latest_screenshot_data_url}")`;
      spotBackdrop.classList.add("has-shot");
      spotEl.classList.add("has-shot");
    } else {
      spotBackdrop.style.backgroundImage = "";
      spotBackdrop.classList.remove("has-shot");
      spotEl.classList.remove("has-shot");
    }
  }

  // 3. Фон из последнего скриншота для Misty Stage (в Custom приоритет у своего фона)
  const mistyShotLayer = document.getElementById("misty-screenshot-layer");
  const mistyShotScrim = document.getElementById("misty-screenshot-scrim");
  if (mistyShotLayer && mistyShotScrim) {
    if (isMistyTheme && t.latest_screenshot_data_url) {
      mistyShotLayer.style.backgroundImage = `url("${t.latest_screenshot_data_url}")`;
      mistyShotLayer.classList.add("has-shot");
      mistyShotScrim.classList.add("has-shot");
    } else {
      mistyShotLayer.style.backgroundImage = "";
      mistyShotLayer.classList.remove("has-shot");
      mistyShotScrim.classList.remove("has-shot");
    }
  }

  if (spotStatus) {
    if (t.conflicts_count > 0) {
      spotStatus.style.display = "inline-flex";
      spotStatus.textContent = `⚠ ${t.conflicts_count} конфл.`;
      spotStatus.style.cursor = "pointer";
      spotStatus.onclick = () => openProfileInspector(profile.id);
    } else if (updateInfo && updateInfo.has_update) {
      spotStatus.style.display = "inline-flex";
      spotStatus.textContent = `↑ Доступна v${updateInfo.latest_version_number}`;
      spotStatus.style.cursor = "pointer";
      spotStatus.onclick = () => openProfileInspector(profile.id);
    } else {
      spotStatus.style.display = "none";
      spotStatus.onclick = null;
    }
  }

  // 4. Живые чипы телеметрии для Spotlight и Misty Stage
  const buildChips = () => {
    const chips = [];
    if (telemetry) {
      const modLabel =
        t.enabled_mods_count < t.mods_count
          ? `${t.enabled_mods_count}/${t.mods_count} модов`
          : `${t.mods_count} модов`;
      chips.push(createTelemetryChip(`${modLabel} • ${t.shaders_count} шейд.`));
      chips.push(createTelemetryChip(formatDiskBytes(t.disk_size_bytes)));
    }
    chips.push(
      createTelemetryChip(
        `Java ${t.java_major} • ${t.java_source}`,
        telemetry ? (t.java_ready ? "ok" : "warn") : ""
      )
    );
    chips.push(createTelemetryChip(`RAM ${t.ram_mb} МБ`));
    if (telemetry) {
      if (t.conflicts_count > 0) {
        chips.push(
          createTelemetryChip(
            `⚠ ${t.conflicts_count} конфл.`,
            t.has_conflict_errors ? "err" : "warn",
            () => openProfileInspector(profile.id)
          )
        );
      } else {
        chips.push(createTelemetryChip("✓ Без конфликтов", "ok"));
      }
    }
    if (profile.modrinth_project_id && updateInfo) {
      if (updateInfo.has_update) {
        chips.push(
          createTelemetryChip(
            `↑ Обновление v${updateInfo.latest_version_number}`,
            "warn",
            () => openProfileInspector(profile.id)
          )
        );
      } else {
        chips.push(createTelemetryChip("✓ Сборка актуальна", "ok"));
      }
    }
    return chips;
  };

  for (const containerId of ["spotlight-telemetry-chips", "misty-telemetry-chips"]) {
    const box = document.getElementById(containerId);
    if (!box) continue;
    box.innerHTML = "";
    for (const chip of buildChips()) {
      box.appendChild(chip);
    }
  }
}

async function refreshProfileTelemetry(profile, { force = false } = {}) {
  if (!profile) return;
  const cached = telemetryCache.get(profile.id) || null;
  const updKey = `${profile.id}:${profile.modrinth_version_id || ""}`;
  const cachedUpd = updateStatusCache.get(updKey) || null;
  renderTelemetryUi(profile, cached, cachedUpd);

  const seq = ++telemetryReqSeq;
  try {
    const fresh = await invoke("get_profile_telemetry_cmd", { profileId: profile.id });
    telemetryCache.set(profile.id, fresh);
    if (seq !== telemetryReqSeq || appState?.active_profile_id !== profile.id) return;
    renderTelemetryUi(profile, fresh, updateStatusCache.get(updKey) || null);
  } catch (e) {
    // Тихо игнорируем сбой телеметрии, чтобы не мешать UI
  }

  if (profile.modrinth_project_id && (force || !updateStatusCache.has(updKey))) {
    try {
      const upd = await invoke("check_modpack_update_cmd", { profileId: profile.id });
      updateStatusCache.set(updKey, upd);
      if (appState?.active_profile_id === profile.id) {
        renderTelemetryUi(profile, telemetryCache.get(profile.id) || null, upd);
      }
    } catch (e) {
      // Офлайн или лимит API — не показываем ошибку на главном экране
    }
  }
}

// --- Рендер сборок и состояния ---
function renderSkinQuickAccounts() {
  const list = document.getElementById("skin-accounts-list");
  if (!list || !appState) return;
  list.innerHTML = "";
  if (!appState.accounts || !appState.accounts.length) {
    list.appendChild(createEmptyStateCard("Нет сохранённых аккаунтов", "Добавить аккаунт", openAccountsManager));
    return;
  }
  for (const acc of appState.accounts) {
    const isActive = acc.id === appState.active_account_id;
    const row = document.createElement("div");
    row.className = "skin-acc-chip" + (isActive ? " active" : "");

    const left = document.createElement("div");
    left.style.cssText = "display:flex; align-items:center; gap:10px; min-width:0; flex:1;";
    const avatarWrap = document.createElement("div");
    avatarWrap.className = "skin-acc-avatar";
    avatarWrap.appendChild(createPixelHeadAvatar(acc.skin_url, 32, acc));
    left.appendChild(avatarWrap);

    const meta = document.createElement("div");
    meta.style.minWidth = "0";
    const nameEl = document.createElement("div");
    nameEl.style.cssText = "font-weight:800; font-size:13px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;";
    nameEl.textContent = acc.username;
    const typeEl = document.createElement("div");
    typeEl.style.cssText = "font-size:11px; color:var(--text-muted);";
    typeEl.textContent = accountTypeLabel(acc.account_type);
    meta.appendChild(nameEl);
    meta.appendChild(typeEl);
    left.appendChild(meta);

    const badge = document.createElement("span");
    badge.className = "titlebar-badge";
    badge.textContent = isActive ? "Активен" : "Выбрать";
    row.appendChild(left);
    row.appendChild(badge);
    row.onclick = async () => {
      if (isActive) return;
      appState = await invoke("select_account", { accountId: acc.id });
      renderState();
    };
    list.appendChild(row);
  }
}

async function refreshInstalledProjectIds(profileId) {
  if (!profileId) {
    installedProjectIds = new Set();
    installedItemsByProject = new Map();
    return;
  }
  try {
    const details = await invoke("inspect_profile", { profileId });
    const ids = new Set();
    const byProj = new Map();
    for (const item of [...(details.mods || []), ...(details.shaders || []), ...(details.resourcepacks || [])]) {
      if (item.project_id) {
        ids.add(item.project_id);
        byProj.set(item.project_id, item);
      }
    }
    installedProjectIds = ids;
    installedItemsByProject = byProj;
  } catch (e) {
    installedProjectIds = new Set();
    installedItemsByProject = new Map();
  }
}

function renderState() {
  if (!appState) return;
  const activeAcc = appState.accounts.find((a) => a.id === appState.active_account_id) || appState.accounts[0];
  if (activeAcc) {
    document.getElementById("sidebar-username").textContent = activeAcc.username;
    document.getElementById("sidebar-acc-type").textContent = accountTypeLabel(activeAcc.account_type);
    document.getElementById("sidebar-avatar").innerHTML =
      activeAcc.account_type === "microsoft" ? voidSvg("voidMark") : activeAcc.account_type === "elyby" ? voidSvg("globe") : voidSvg("cube");
    loadSkinImageForAccount(activeAcc);
  } else {
    document.getElementById("sidebar-username").textContent = "Нет аккаунта";
    document.getElementById("sidebar-acc-type").textContent = "Нажмите для входа";
    document.getElementById("sidebar-avatar").innerHTML = voidSvg("cube");
    loadSkinImage(null);
  }

  const activeProf = appState.profiles.find((p) => p.id === appState.active_profile_id) || appState.profiles[0];
  if (activeProf) {
    const displayTitle = formatDisplayProfileName(activeProf.name);
    document.getElementById("misty-hud-pill").textContent =
      `● ${activeProf.loader.toUpperCase()} • MC ${activeProf.mc_version}`;
    document.getElementById("misty-hero-tag").textContent =
      `АКТИВНАЯ СБОРКА • ${activeProf.loader.toUpperCase()} ${activeProf.mc_version}` +
      (activeProf.modrinth_project_id ? " • MODRINTH" : "");
    document.getElementById("misty-hero-title").textContent = displayTitle;
    const spotTitle = document.getElementById("spotlight-title");
    if (spotTitle) spotTitle.textContent = displayTitle;
    refreshInstalledProjectIds(activeProf.id);
    refreshProfileTelemetry(activeProf);
  }

  const select = document.getElementById("dock-profile-select");
  const grid = document.getElementById("profiles-grid");
  const mistyPills = document.getElementById("misty-profile-pills");
  select.innerHTML = "";
  grid.innerHTML = "";
  mistyPills.innerHTML = "";

  for (const p of appState.profiles) {
    const displayName = formatDisplayProfileName(p.name);
    const opt = document.createElement("option");
    opt.value = p.id;
    opt.textContent = `${displayName} (${p.mc_version})`;
    if (p.id === appState.active_profile_id) opt.selected = true;
    select.appendChild(opt);

    const isActive = p.id === appState.active_profile_id;
    const hasModrinth = Boolean(p.modrinth_project_id);

    // Чип быстрого выбора в Misty Stage
    const pill = document.createElement("button");
    pill.className = "misty-prof-chip" + (isActive ? " active" : "");
    pill.innerHTML = `${profileIcoSvg(p.icon)}<span>${escapeHtml(displayName)}</span>`;
    pill.onclick = async () => {
      appState = await invoke("select_profile", { profileId: p.id });
      renderState();
    };
    mistyPills.appendChild(pill);

    // Карточка в сетке
    const card = document.createElement("div");
    card.className = "bloom-card stagger-enter" + (isActive ? " profile-card-active" : "");
    card.style.setProperty("--stagger-i", String(Math.min(grid.children.length, 8)));
    card.innerHTML = `
      <div style="display:flex; justify-content:space-between; align-items:center;">
        <span class="profile-card-ico">${profileIcoSvg(p.icon)}</span>
        <div style="display:flex; align-items:center; gap:6px;">
          ${hasModrinth ? "<span class=\"titlebar-badge\" title=\"Привязано к Modrinth\">Modrinth</span>" : ""}
          <span class="titlebar-badge">${p.loader.toUpperCase()}</span>
          <button class="btn-danger-soft" data-act="del" title="Удалить сборку с ПК" style="padding:4px 9px; font-size:12px;">${voidSvg("trash")}</button>
        </div>
      </div>
      <div style="font-weight:800; font-size:15px; margin-top:8px;">${escapeHtml(displayName)}</div>
      <div style="font-size:12px; color:var(--text-muted); margin-top:2px;">
        Minecraft ${escapeHtml(p.mc_version)}${p.modrinth_version_number ? " • v" + escapeHtml(p.modrinth_version_number) : ""}
      </div>
      <div class="profile-actions">
        <button class="btn-soft" data-act="inspect" style="flex:1;">Состав</button>
        ${isActive
          ? '<span class="profile-active-badge">✓ Активна</span>'
          : '<button class="btn-soft" data-act="select" style="flex:1;">Выбрать</button>'}
      </div>
    `;
    const selBtn = card.querySelector("[data-act=select]");
    if (selBtn) {
      selBtn.onclick = async () => {
        appState = await invoke("select_profile", { profileId: p.id });
        renderState();
      };
    }
    card.querySelector("[data-act=inspect]").onclick = () => openProfileInspector(p.id);
    card.querySelector("[data-act=del]").onclick = () => askDeleteProfile(p.id, p.name);
    grid.appendChild(card);
  }

  const ramMb = appState.settings.ram_mb || 4096;
  document.getElementById("ram-slider").value = ramMb;
  document.getElementById("ram-label").textContent = `${ramMb} МБ (${(ramMb / 1024).toFixed(1)} ГБ)`;
  document.getElementById("win-width").value = appState.settings.width;
  document.getElementById("win-height").value = appState.settings.height;
  const chkFs = document.getElementById("chk-fullscreen");
  if (chkFs) chkFs.checked = Boolean(appState.settings.fullscreen);
  const chkClose = document.getElementById("chk-close-on-launch");
  if (chkClose) chkClose.checked = Boolean(appState.settings.close_on_launch);
  renderSkinQuickAccounts();
}

document.getElementById("dock-profile-select").onchange = async (e) => {
  appState = await invoke("select_profile", { profileId: e.target.value });
  renderState();
};

// --- Инспектор состава сборки и обновления с Modrinth ---
const inspModal = document.getElementById("inspector-modal");
let inspectorSearchQuery = "";
let inspectorFilterMode = "all";
let inspectedModUpdates = new Map();
let conflictsBannerCollapsed = false;
document.getElementById("close-insp-modal").onclick = () => {
  inspModal.classList.remove("open");
  const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
  if (activeProf) refreshProfileTelemetry(activeProf, { force: true });
};

document.querySelectorAll(".insp-tab").forEach((tab) => {
  tab.onclick = () => {
    inspectorCategory = tab.dataset.cat;
    inspectorSearchQuery = "";
    const inp = document.getElementById("inspector-search-input");
    const clr = document.getElementById("inspector-search-clear");
    if (inp) inp.value = "";
    if (clr) clr.style.display = "none";
    document.querySelectorAll(".insp-tab").forEach((t) => t.classList.remove("active"));
    tab.classList.add("active");
    syncSlidingIndicator(
      document.getElementById("inspector-tabs-bar"),
      tab,
      document.getElementById("insp-tab-indicator")
    );
    renderInspectorList();
  };
});

function formatSizeKb(kb) {
  if (kb >= 1024) return (kb / 1024).toFixed(1) + " МБ";
  return kb + " КБ";
}

function renderUpdatePanel(profile) {
  const panel = document.getElementById("insp-update-panel");
  panel.innerHTML = "";

  if (!profile.modrinth_project_id) {
    const compactRow = document.createElement("div");
    compactRow.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:10px; flex-wrap:wrap;";
    const label = document.createElement("span");
    label.style.cssText = "font-weight:700; font-size:12px; color:var(--text-muted); display:inline-flex; align-items:center; gap:6px;";
    label.innerHTML = `${voidSvg("link")}<span>Сборка не привязана к Modrinth / CurseForge</span>`;

    const toggleFormBtn = document.createElement("button");
    toggleFormBtn.type = "button";
    toggleFormBtn.className = "btn-soft";
    toggleFormBtn.style.cssText = "padding:5px 12px; font-size:12px;";
    toggleFormBtn.innerHTML = `${voidSvg("link")}<span>Привязать</span>`;

    const form = document.createElement("div");
    form.style.cssText = "display:none; gap:8px; width:100%; margin-top:4px;";
    const inp = document.createElement("input");
    inp.className = "input-bloom";
    inp.style.flex = "1";
    inp.placeholder = "Вставьте ссылку на сборку Modrinth или её slug (например: fabulously-optimized)";
    const linkBtn = document.createElement("button");
    linkBtn.className = "btn-primary";
    linkBtn.style.cssText = "padding:7px 14px; font-size:12px;";
    linkBtn.textContent = "Привязать";
    linkBtn.onclick = async () => {
      if (!inp.value.trim()) return;
      linkBtn.disabled = true;
      linkBtn.textContent = "Поиск...";
      try {
        appState = await invoke("link_modpack_modrinth_cmd", {
          profileId: profile.id,
          slugOrUrl: inp.value.trim(),
        });
        renderState();
        openProfileInspector(profile.id);
        showToast("Сборка привязана к Modrinth", "success");
      } catch (err) {
        showToast(err, "error");
        linkBtn.disabled = false;
        linkBtn.textContent = "Привязать";
      }
    };
    toggleFormBtn.onclick = () => {
      const shown = form.style.display === "flex";
      form.style.display = shown ? "none" : "flex";
      if (!shown) inp.focus();
    };
    form.appendChild(inp);
    form.appendChild(linkBtn);
    compactRow.appendChild(label);
    compactRow.appendChild(toggleFormBtn);
    panel.appendChild(compactRow);
    panel.appendChild(form);
    return;
  }

  const row = document.createElement("div");
  row.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:10px;";

  const statusText = document.createElement("div");
  statusText.style.fontWeight = "700";
  statusText.textContent = `Modrinth ID: ${profile.modrinth_project_id}` +
    (profile.modrinth_version_number ? ` • Текущая версия: ${profile.modrinth_version_number}` : "");

  const checkBtn = document.createElement("button");
  checkBtn.className = "btn-soft";
  checkBtn.innerHTML = `${voidSvg("refresh")}<span>Проверить обновления</span>`;

  const detailsArea = document.createElement("div");
  detailsArea.style.display = "none";

  checkBtn.onclick = async () => {
    checkBtn.disabled = true;
    checkBtn.textContent = "Проверка...";
    try {
      const info = await invoke("check_modpack_update_cmd", { profileId: profile.id });
      detailsArea.style.display = "flex";
      detailsArea.style.flexDirection = "column";
      detailsArea.style.gap = "8px";
      detailsArea.innerHTML = "";

      if (!info.has_update) {
        const okMsg = document.createElement("div");
        okMsg.style.cssText = "font-weight:800; color:#4ade80;";
        okMsg.textContent = `✓ У вас установлена актуальная версия (${info.latest_version_number})`;
        detailsArea.appendChild(okMsg);
      } else {
        const updHead = document.createElement("div");
        updHead.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:10px;";
        const title = document.createElement("div");
        title.style.cssText = "font-weight:800; color:var(--accent-deep);";
        title.textContent = `Доступно обновление: ${info.latest_name} (${info.latest_version_number})`;

        const applyBtn = document.createElement("button");
        applyBtn.className = "btn-primary";
        applyBtn.style.padding = "8px 16px";
        applyBtn.style.fontSize = "13px";
        applyBtn.textContent = "Обновить сборку";
        applyBtn.onclick = async () => {
          applyBtn.disabled = true;
          applyBtn.textContent = "Обновление...";
          try {
            startMrpackInstallUi(profile.modrinth_project_id, `Обновление ${profile.name}`);
            appState = await invoke("update_modpack_cmd", { profileId: profile.id });
            finishMrpackInstallUi(null);
            renderState();
            await openProfileInspector(profile.id);
            showToast("Сборка обновлена до версии " + info.latest_version_number + " (миры сохранены в бэкап)", "success");
          } catch (err) {
            finishMrpackInstallUi(err);
            showToast("Ошибка обновления сборки: " + err, "error");
            applyBtn.disabled = false;
            applyBtn.textContent = "Обновить сборку";
          }
        };

        updHead.appendChild(title);
        updHead.appendChild(applyBtn);
        detailsArea.appendChild(updHead);

        if (info.changelog && info.changelog.trim().length > 0) {
          const ch = document.createElement("div");
          ch.className = "changelog-box";
          ch.textContent = info.changelog;
          detailsArea.appendChild(ch);
        }
      }
    } catch (err) {
      showToast(err, "error");
    } finally {
      checkBtn.disabled = false;
      checkBtn.textContent = "Проверить обновления";
    }
  };

  row.appendChild(statusText);
  row.appendChild(checkBtn);
  panel.appendChild(row);
  panel.appendChild(detailsArea);
}

function renderInspectorConflictsBanner() {
  const banner = document.getElementById("insp-conflicts-banner");
  if (!banner) return;
  if (!inspectedConflicts || !inspectedConflicts.length) {
    banner.style.display = "none";
    banner.innerHTML = "";
    return;
  }
  const hasErr = inspectedConflicts.some((w) => w.severity === "error");
  banner.className = "conflict-banner" + (hasErr ? " has-error" : "") + (conflictsBannerCollapsed ? " collapsed" : "");
  banner.style.display = "flex";
  banner.innerHTML = "";
  const pid = inspectedDetails?.profile?.id;

  const headerBtn = document.createElement("button");
  headerBtn.type = "button";
  headerBtn.className = "conflict-banner-header";
  headerBtn.innerHTML = `<span>Конфликты сборки (${inspectedConflicts.length})</span>${voidSvg("chevronDown")}`;
  headerBtn.onclick = () => {
    conflictsBannerCollapsed = !conflictsBannerCollapsed;
    banner.classList.toggle("collapsed", conflictsBannerCollapsed);
  };
  banner.appendChild(headerBtn);

  const body = document.createElement("div");
  body.className = "conflict-banner-body";

  for (const w of inspectedConflicts) {
    const line = document.createElement("div");
    line.innerHTML = `<b>${escapeHtml(w.title)}:</b> ${escapeHtml(w.detail)}`;
    body.appendChild(line);

    if (pid && Array.isArray(w.files) && w.files.length > 0) {
      for (const fname of w.files) {
        const fRow = document.createElement("div");
        fRow.className = "conflict-item-row";

        const fLabel = document.createElement("span");
        fLabel.style.cssText = "font-family:monospace; font-size:11px; word-break:break-all; min-width:0; flex:1;";
        fLabel.textContent = fname;

        const acts = document.createElement("div");
        acts.className = "conflict-actions";

        const disBtn = document.createElement("button");
        disBtn.type = "button";
        disBtn.className = "btn-soft";
        disBtn.style.cssText = "padding:3px 9px; font-size:11px;";
        disBtn.textContent = "Отключить";
        disBtn.onclick = async () => {
          disBtn.disabled = true;
          try {
            await invoke("resolve_mod_conflict_cmd", { profileId: pid, action: "disable", filename: fname });
            showToast(`Отключён: ${fname}`, "info");
            await openProfileInspector(pid);
          } catch (err) {
            disBtn.disabled = false;
            showToast("Ошибка: " + err, "error");
          }
        };

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn-danger-soft";
        delBtn.style.cssText = "padding:3px 9px; font-size:11px;";
        delBtn.textContent = w.code === "duplicate_mod_id" ? "Удалить дубликат" : "Удалить";
        delBtn.onclick = async () => {
          const ok = await askConfirm(`Удалить файл ${fname}?`, "Файл будет удалён из папки mods/.", "Удалить", true);
          if (!ok) return;
          delBtn.disabled = true;
          try {
            await invoke("resolve_mod_conflict_cmd", { profileId: pid, action: "delete", filename: fname });
            showToast(`Удалён: ${fname}`, "info");
            await openProfileInspector(pid);
          } catch (err) {
            delBtn.disabled = false;
            showToast("Ошибка: " + err, "error");
          }
        };

        acts.appendChild(disBtn);
        acts.appendChild(delBtn);
        fRow.appendChild(fLabel);
        fRow.appendChild(acts);
        body.appendChild(fRow);
      }
    }
  }
  banner.appendChild(body);
}

function updateInspectorCounts() {
  if (!inspectedDetails) return;
  document.getElementById("cnt-mod").textContent = inspectedDetails.mods.length;
  document.getElementById("cnt-shader").textContent = inspectedDetails.shaders.length;
  document.getElementById("cnt-resourcepack").textContent = inspectedDetails.resourcepacks.length;
  document.getElementById("cnt-world").textContent = inspectedDetails.worlds.length;
}

async function openProfileInspector(profileId) {
  inspModal.classList.add("open");
  inspectorSearchQuery = "";
  inspectorFilterMode = "all";
  inspectedModUpdates = new Map();
  const inp = document.getElementById("inspector-search-input");
  const clr = document.getElementById("inspector-search-clear");
  if (inp) inp.value = "";
  if (clr) clr.style.display = "none";

  const inspListInit = document.getElementById("insp-items-list");
  renderSkeletonList(inspListInit, 5);
  requestAnimationFrame(() => {
    const bar = document.getElementById("inspector-tabs-bar");
    syncSlidingIndicator(bar, bar?.querySelector(".insp-tab.active"), document.getElementById("insp-tab-indicator"));
  });

  let details, conflicts, backups;
  try {
    [details, conflicts, backups] = await Promise.all([
      invoke("inspect_profile", { profileId }),
      invoke("scan_profile_conflicts_cmd", { profileId }).catch(() => []),
      invoke("list_world_backups_cmd", { profileId }).catch(() => []),
    ]);
  } catch (err) {
    inspListInit.innerHTML = "";
    inspListInit.appendChild(createErrorStateCard("Не удалось загрузить состав сборки: " + err, () => openProfileInspector(profileId)));
    return;
  }

  inspectedDetails = details;
  inspectedConflicts = Array.isArray(conflicts) ? conflicts : [];
  inspectedBackups = Array.isArray(backups) ? backups : [];

  const p = inspectedDetails.profile;
  document.getElementById("insp-icon").innerHTML = profileIcoSvg(p.icon);
  document.getElementById("insp-title").textContent = formatDisplayProfileName(p.name);
  document.getElementById("insp-loader").textContent = p.loader.toUpperCase();
  document.getElementById("insp-subtitle").textContent = `Minecraft ${p.mc_version} • Занимает ${inspectedDetails.total_size_mb} МБ на диске`;

  renderInspectorConflictsBanner();
  renderUpdatePanel(p);
  updateInspectorCounts();

  document.getElementById("insp-open-folder").onclick = () => invoke("open_profile_folder", { profileId: p.id, subfolder: null });
  document.getElementById("insp-verify-integrity").onclick = async () => {
    const btn = document.getElementById("insp-verify-integrity");
    btn.disabled = true;
    btn.textContent = "Проверка...";
    try {
      const rep = await invoke("verify_and_repair_profile_cmd", { profileId: p.id });
      if (rep.ok && rep.repaired_files === 0) {
        showToast(`Целостность OK: проверено ${rep.checked_files} файлов, ошибок не найдено.`, "success");
      } else if (rep.ok) {
        showToast(`Восстановлено файлов: ${rep.repaired_files} из ${rep.checked_files}.`, "success");
      } else {
        showToast(`Найдены битые моды (${rep.corrupted_mods.length}): ${rep.corrupted_mods.join(", ")}`, "error", 6500);
      }
    } catch (err) {
      showToast("Ошибка проверки целостности: " + err, "error");
    } finally {
      btn.disabled = false;
      btn.textContent = "Проверить целостность";
    }
  };
  document.getElementById("insp-export-mrpack").onclick = async () => {
    if (!saveDialog) return;
    const out = await saveDialog({
      defaultPath: `${p.name.replace(/[^\w\-а-яА-Я ]+/g, "_")}.mrpack`,
      filters: [{ name: "Modrinth Modpack", extensions: ["mrpack"] }],
    });
    if (!out) return;
    try {
      await invoke("export_mrpack_cmd", { profileId: p.id, outputPath: out });
      showToast("Сборка экспортирована в .mrpack", "success");
    } catch (err) {
      showToast("Ошибка экспорта: " + err, "error");
    }
  };
  document.getElementById("insp-delete-profile").onclick = () => {
    inspModal.classList.remove("open");
    askDeleteProfile(p.id, p.name);
  };

  renderInspectorList();

  invoke("check_profile_mod_updates_cmd", { profileId: p.id })
    .then((updates) => {
      if (!inspModal.classList.contains("open") || inspectedDetails?.profile?.id !== p.id) return;
      inspectedModUpdates = new Map((updates || []).map((u) => [u.filename, u]));
      renderInspectorList();
    })
    .catch(() => {});

  invoke("resolve_profile_modrinth_meta", { profileId: p.id, category: null })
    .then(async (updated) => {
      if (!updated) return;
      if (!inspModal.classList.contains("open")) return;
      if (!inspectedDetails || inspectedDetails.profile.id !== p.id) return;
      inspectedDetails = await invoke("inspect_profile", { profileId: p.id });
      if (!inspModal.classList.contains("open")) return;
      if (!inspectedDetails || inspectedDetails.profile.id !== p.id) return;
      renderInspectorList();
    })
    .catch(() => {});
}

function ensureInspectorSearchBar(listEl) {
  if (!listEl || !listEl.parentElement) return null;
  let bar = document.getElementById("inspector-search-bar");
  if (!bar) {
    bar = document.createElement("div");
    bar.id = "inspector-search-bar";
    bar.style.cssText = "display:flex; flex-direction:column; gap:8px;";

    const searchWrap = document.createElement("div");
    searchWrap.className = "local-filter-bar";
    searchWrap.style.marginBottom = "0";

    const input = document.createElement("input");
    input.id = "inspector-search-input";
    input.type = "text";
    input.className = "local-filter-input";
    input.placeholder = "Поиск по файлам сборки...";
    input.value = inspectorSearchQuery;

    const clearBtn = document.createElement("button");
    clearBtn.id = "inspector-search-clear";
    clearBtn.type = "button";
    clearBtn.className = "local-filter-clear";
    clearBtn.textContent = "✕";
    clearBtn.style.display = inspectorSearchQuery ? "inline-flex" : "none";

    input.addEventListener("input", () => {
      inspectorSearchQuery = input.value;
      clearBtn.style.display = inspectorSearchQuery ? "inline-flex" : "none";
      renderInspectorList();
    });
    clearBtn.addEventListener("click", () => {
      inspectorSearchQuery = "";
      input.value = "";
      clearBtn.style.display = "none";
      input.focus();
      renderInspectorList();
    });

    searchWrap.appendChild(input);
    searchWrap.appendChild(clearBtn);

    const chipsRow = document.createElement("div");
    chipsRow.id = "insp-filter-chips";
    chipsRow.className = "insp-filter-chips";
    for (const [mode, label] of [
      ["all", "Все"],
      ["disabled", "Выключенные"],
      ["updates", "С обновлениями"],
    ]) {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "insp-filter-chip" + (inspectorFilterMode === mode ? " active" : "");
      chip.dataset.inspFilter = mode;
      chip.textContent = label;
      chip.onclick = () => {
        inspectorFilterMode = mode;
        renderInspectorList();
      };
      chipsRow.appendChild(chip);
    }

    bar.appendChild(searchWrap);
    bar.appendChild(chipsRow);
    listEl.parentElement.insertBefore(bar, listEl);
  }
  const updChip = bar.querySelector('[data-insp-filter="updates"]');
  if (updChip) {
    updChip.style.display = inspectorCategory === "mod" ? "inline-flex" : "none";
    updChip.textContent = inspectedModUpdates.size > 0
      ? `С обновлениями (${inspectedModUpdates.size})`
      : "С обновлениями";
  }
  const disChip = bar.querySelector('[data-insp-filter="disabled"]');
  if (disChip) {
    disChip.style.display = inspectorCategory === "world" ? "none" : "inline-flex";
  }
  bar.querySelectorAll(".insp-filter-chip").forEach((c) => {
    c.classList.toggle("active", c.dataset.inspFilter === inspectorFilterMode);
  });
  return bar;
}

function getInspectorCategoryArray(cat) {
  if (!inspectedDetails) return [];
  if (cat === "mod") return inspectedDetails.mods;
  if (cat === "shader") return inspectedDetails.shaders;
  if (cat === "resourcepack") return inspectedDetails.resourcepacks;
  if (cat === "world") return inspectedDetails.worlds;
  return [];
}

function createInspectorItemRow(item, pid) {
  const row = document.createElement("div");
  row.className = "inspector-row" + (item.enabled ? "" : " disabled-item");

  const left = document.createElement("div");
  left.style.cssText = "display:flex; align-items:center; gap:10px; min-width:0; flex:1;";
  const iconBox = buildEntryIconEl(item.icon_url, item.category || inspectorCategory);
  const infoWrap = document.createElement("div");
  infoWrap.style.minWidth = "0";
  const title = document.createElement("div");
  title.style.cssText = "font-weight:800; font-size:13px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;";
  title.textContent = item.title || item.name;
  const sub = document.createElement("div");
  sub.style.cssText = "font-size:11px; color:var(--text-muted); white-space:nowrap; overflow:hidden; text-overflow:ellipsis;";
  sub.textContent = `${item.filename} • ${formatSizeKb(item.size_kb)}`;
  infoWrap.appendChild(title);
  infoWrap.appendChild(sub);
  left.appendChild(iconBox);
  left.appendChild(infoWrap);

  const right = document.createElement("div");
  right.style.cssText = "display:flex; gap:6px; flex-shrink:0;";

  if (inspectorCategory === "world") {
    const bkpBtn = document.createElement("button");
    bkpBtn.className = "btn-soft";
    bkpBtn.style.cssText = "padding:6px 10px; font-size:12px;";
    bkpBtn.textContent = "Бэкап";
    bkpBtn.onclick = async () => {
      bkpBtn.disabled = true;
      bkpBtn.textContent = "Архивация...";
      try {
        const info = await invoke("backup_world_cmd", { profileId: pid, worldName: item.filename });
        inspectedBackups.unshift(info);
        renderInspectorList();
        showToast(`Бэкап мира «${item.filename}» создан (${formatSizeKb(info.size_kb)})`, "success");
      } catch (err) {
        showToast("Ошибка бэкапа: " + err, "error");
        bkpBtn.disabled = false;
        bkpBtn.textContent = "Бэкап";
      }
    };
    right.appendChild(bkpBtn);
  } else {
    const updInfo = inspectorCategory === "mod" ? inspectedModUpdates.get(item.filename) : null;
    if (updInfo) {
      const updBtn = document.createElement("button");
      updBtn.type = "button";
      updBtn.className = "btn-primary";
      updBtn.style.cssText = "padding:5px 10px; font-size:11px;";
      updBtn.textContent = `Обновить → v${updInfo.latest_version_number}`;
      updBtn.onclick = async () => {
        updBtn.disabled = true;
        updBtn.textContent = "Обновление...";
        try {
          await invoke("install_provider_content_cmd", {
            provider: "modrinth",
            profileId: pid,
            projectId: updInfo.project_id,
            versionId: updInfo.latest_version_id,
            projectType: "mod",
          });
          showToast(`Обновлено: ${item.title || item.name}`, "success");
          await openProfileInspector(pid);
        } catch (err) {
          updBtn.disabled = false;
          updBtn.textContent = `Обновить → v${updInfo.latest_version_number}`;
          showToast("Ошибка обновления: " + err, "error");
        }
      };
      right.appendChild(updBtn);
    }

    const switchLbl = document.createElement("label");
    switchLbl.className = "m3-switch";
    switchLbl.title = item.enabled ? "Отключить" : "Включить";
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = Boolean(item.enabled);
    const track = document.createElement("span");
    track.className = "m3-switch-track";
    const thumb = document.createElement("span");
    thumb.className = "m3-switch-thumb";
    track.appendChild(thumb);
    switchLbl.appendChild(cb);
    switchLbl.appendChild(track);
    cb.onchange = async () => {
      cb.disabled = true;
      try {
        const newName = await invoke("toggle_profile_item", {
          profileId: pid,
          category: inspectorCategory,
          filename: item.filename,
        });
        item.filename = newName;
        item.enabled = !newName.endsWith(".disabled");
        renderInspectorList();
      } catch (err) {
        cb.disabled = false;
        cb.checked = Boolean(item.enabled);
        showToast("Ошибка переключения: " + err, "error");
      }
    };
    right.appendChild(switchLbl);
  }

  const delBtn = document.createElement("button");
  delBtn.type = "button";
  delBtn.className = "btn-danger-soft";
  delBtn.style.cssText = "padding:6px 10px; font-size:12px;";
  delBtn.title = "Удалить из сборки";
  delBtn.innerHTML = voidSvg("trash");
  delBtn.onclick = async (e) => {
    e.stopPropagation();
    if (inspectorCategory === "world") {
      const ok = await askConfirm(
        `Удалить мир «${item.filename}»?`,
        "Папка сохранения мира будет удалена без возможности восстановления. Рекомендуем сначала сделать бэкап.",
        "Удалить мир",
        true
      );
      if (!ok) return;
    }
    delBtn.disabled = true;
    try {
      await invoke("delete_profile_item", {
        profileId: pid,
        category: inspectorCategory,
        filename: item.filename,
      });
      const arr = getInspectorCategoryArray(inspectorCategory);
      const idx = arr.findIndex((x) => x.filename === item.filename);
      if (idx !== -1) arr.splice(idx, 1);
      updateInspectorCounts();
      renderInspectorList();
      showToast(`Удалено: ${item.title || item.name}`, "info");
    } catch (err) {
      delBtn.disabled = false;
      showToast("Ошибка удаления: " + err, "error");
    }
  };
  right.appendChild(delBtn);

  row.appendChild(left);
  row.appendChild(right);
  return row;
}

function renderInstanceSettingsTab(listEl, p) {
  const cfg = p.instance_settings || {};
  const globalCfg = appState?.settings || { ram_mb: 4096, width: 1280, height: 720 };

  const form = document.createElement("div");
  form.className = "instance-settings-form";
  form.innerHTML = `
    <div style="font-size:12px; color:var(--text-muted);">
      Оставьте поля пустыми или снимите переопределение, чтобы использовать глобальные настройки лаунчера.
    </div>
    <label style="font-size:13px; font-weight:700;">
      ОЗУ для этой сборки: <span id="inst-ram-val" style="color:var(--accent-deep);">${cfg.ram_mb ? cfg.ram_mb + " МБ" : "По умолчанию (" + globalCfg.ram_mb + " МБ)"}</span>
      <input type="range" id="inst-ram-slider" min="0" max="16384" step="512" value="${cfg.ram_mb || 0}" style="width:100%; margin-top:6px; accent-color:var(--accent);" />
    </label>
    <div style="display:flex; flex-direction:column; gap:6px;">
      <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:6px;">
        <span style="font-size:12px; font-weight:700;">Дополнительные JVM-флаги</span>
        <div style="display:flex; gap:6px;">
          <button type="button" class="btn-soft" id="btn-preset-aikar" style="padding:4px 10px; font-size:11px;">Пресет Aikar's</button>
          <button type="button" class="btn-soft" id="btn-preset-genzgc" style="padding:4px 10px; font-size:11px;">Пресет GenZGC (Java 21)</button>
        </div>
      </div>
      <input class="input-bloom" id="inst-jvm-args" value="${escapeHtml(cfg.jvm_args || "")}" placeholder="Например: -XX:+UseG1GC -XX:+ParallelRefProcEnabled" />
    </div>
    <div style="display:flex; flex-direction:column; gap:6px;">
      <span style="font-size:12px; font-weight:700;">Свой путь к бинарнику Java (опционально)</span>
      <input class="input-bloom" id="inst-java-path" value="${escapeHtml(cfg.java_path || "")}" placeholder="Оставьте пустым для авто-Java Adoptium" />
    </div>
    <div style="display:flex; gap:10px; align-items:center;">
      <input class="input-bloom" id="inst-win-w" type="number" value="${cfg.width || ""}" placeholder="Ширина (${globalCfg.width})" style="flex:1;" />
      <input class="input-bloom" id="inst-win-h" type="number" value="${cfg.height || ""}" placeholder="Высота (${globalCfg.height})" style="flex:1;" />
      <label style="display:flex; align-items:center; gap:6px; font-size:12px; font-weight:700; cursor:pointer;">
        <input type="checkbox" id="inst-fullscreen" ${cfg.fullscreen ? "checked" : ""} style="accent-color:var(--accent);" />
        <span>Fullscreen</span>
      </label>
    </div>
    <button type="button" class="btn-primary" id="btn-save-inst-settings" style="align-self:flex-start;">Сохранить настройки сборки</button>
  `;
  listEl.appendChild(form);

  const slider = form.querySelector("#inst-ram-slider");
  const ramVal = form.querySelector("#inst-ram-val");
  slider.oninput = () => {
    const v = parseInt(slider.value, 10);
    ramVal.textContent = v > 0 ? `${v} МБ` : `По умолчанию (${globalCfg.ram_mb} МБ)`;
  };
  form.querySelector("#btn-preset-aikar").onclick = () => {
    form.querySelector("#inst-jvm-args").value =
      "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20";
  };
  form.querySelector("#btn-preset-genzgc").onclick = () => {
    form.querySelector("#inst-jvm-args").value = "-XX:+UseZGC -XX:+ZGenerational";
  };
  form.querySelector("#btn-save-inst-settings").onclick = async () => {
    const ram = parseInt(slider.value, 10);
    const w = parseInt(form.querySelector("#inst-win-w").value, 10);
    const h = parseInt(form.querySelector("#inst-win-h").value, 10);
    const instanceSettings = {
      ram_mb: ram >= 512 ? ram : null,
      jvm_args: form.querySelector("#inst-jvm-args").value.trim() || null,
      java_path: form.querySelector("#inst-java-path").value.trim() || null,
      width: w > 0 ? w : null,
      height: h > 0 ? h : null,
      fullscreen: form.querySelector("#inst-fullscreen").checked,
    };
    try {
      appState = await invoke("update_profile_settings", {
        profileId: p.id,
        instanceSettings,
      });
      p.instance_settings = instanceSettings;
      if (appState?.active_profile_id === p.id) {
        refreshProfileTelemetry(p);
      }
      showToast("Индивидуальные настройки сборки сохранены", "success");
    } catch (err) {
      showToast("Ошибка сохранения: " + err, "error");
    }
  };
}

function renderInspectorList() {
  if (!inspectedDetails) return;
  const listEl = document.getElementById("insp-items-list");
  const searchBar = ensureInspectorSearchBar(listEl);
  listEl.innerHTML = "";

  if (inspectorCategory === "settings") {
    if (searchBar) searchBar.style.display = "none";
    renderInstanceSettingsTab(listEl, inspectedDetails.profile);
    return;
  }

  const items = getInspectorCategoryArray(inspectorCategory);
  const pid = inspectedDetails.profile.id;

  if (searchBar) {
    searchBar.style.display = items.length > 0 ? "flex" : "none";
  }

  if (items.length === 0 && inspectorCategory !== "world") {
    const empty = document.createElement("div");
    empty.style.cssText = "text-align:center; padding:26px 12px; color:var(--text-muted); font-size:13px;";
    empty.textContent = "В этом разделе сборки пока пусто.";
    const goBtn = document.createElement("button");
    goBtn.className = "btn-soft";
    goBtn.style.marginTop = "10px";
    goBtn.textContent = "Найти и установить на Modrinth";
    goBtn.onclick = async () => {
      inspModal.classList.remove("open");
      appState = await invoke("select_profile", { profileId: pid });
      renderState();
      document.getElementById("modrinth-type").value = inspectorCategory;
      switchTab("mods");
      runModrinthSearch(false);
    };
    const wrap = document.createElement("div");
    wrap.appendChild(goBtn);
    empty.appendChild(wrap);
    listEl.appendChild(empty);
    return;
  }

  const q = inspectorSearchQuery.trim().toLowerCase();
  let filtered = q
    ? items.filter((it) =>
        String(it.title || it.name || "").toLowerCase().includes(q) ||
        String(it.filename || "").toLowerCase().includes(q)
      )
    : items;

  if (inspectorFilterMode === "disabled" && inspectorCategory !== "world") {
    filtered = filtered.filter((it) => !it.enabled);
  } else if (inspectorFilterMode === "updates" && inspectorCategory === "mod") {
    filtered = filtered.filter((it) => inspectedModUpdates.has(it.filename));
  }

  if (!filtered.length && items.length > 0) {
    const msg = q
      ? `По запросу «${inspectorSearchQuery}» ничего не найдено`
      : inspectorFilterMode === "disabled"
      ? "Нет выключенных элементов"
      : "Обновлений модов не найдено";
    listEl.appendChild(createEmptyStateCard(msg, inspectorFilterMode !== "all" ? "Показать все" : null, () => {
      inspectorFilterMode = "all";
      renderInspectorList();
    }));
    return;
  }

  if (inspectorCategory === "world") {
    if (filtered.length === 0) {
      const emptyW = document.createElement("div");
      emptyW.className = "local-empty-hint";
      emptyW.textContent = "Сохранённых миров пока нет.";
      listEl.appendChild(emptyW);
    } else {
      for (const item of filtered) {
        listEl.appendChild(createInspectorItemRow(item, pid));
      }
    }

    if (inspectedBackups.length > 0) {
      const bBox = document.createElement("div");
      bBox.className = "world-backup-box";
      const bHead = document.createElement("div");
      bHead.style.cssText = "font-size:12px; font-weight:800; color:var(--accent-deep);";
      bHead.textContent = `Снимки (бэкапы) миров (${inspectedBackups.length})`;
      bBox.appendChild(bHead);

      for (const b of inspectedBackups) {
        const bRow = document.createElement("div");
        bRow.className = "world-backup-row";
        const dt = b.created_ms ? new Date(b.created_ms).toLocaleString() : "";
        const info = document.createElement("span");
        info.textContent = `${b.world_name} • ${formatSizeKb(b.size_kb)}${dt ? " • " + dt : ""}`;
        const rBtn = document.createElement("button");
        rBtn.className = "btn-soft";
        rBtn.style.cssText = "padding:4px 10px; font-size:11px;";
        rBtn.textContent = "Восстановить";
        rBtn.onclick = async () => {
          const ok = await askConfirm(
            `Восстановить мир «${b.world_name}»?`,
            "Текущая папка этого мира будет заменена выбранным снимком.",
            "Восстановить",
            false
          );
          if (!ok) return;
          rBtn.disabled = true;
          try {
            await invoke("restore_world_backup_cmd", { profileId: pid, backupFilename: b.filename });
            showToast(`Мир «${b.world_name}» восстановлен из бэкапа`, "success");
            await openProfileInspector(pid);
          } catch (err) {
            rBtn.disabled = false;
            showToast("Ошибка восстановления: " + err, "error");
          }
        };
        bRow.appendChild(info);
        bRow.appendChild(rBtn);
        bBox.appendChild(bRow);
      }
      listEl.appendChild(bBox);
    }
    return;
  }

  const enabledItems = filtered.filter((it) => it.enabled);
  const disabledItems = filtered.filter((it) => !it.enabled);

  const activeCol = document.createElement("div");
  activeCol.className = "profile-mods-col";
  const activeHead = document.createElement("div");
  activeHead.className = "profile-mods-col-header";
  activeHead.innerHTML = `<span>✓ Включённые</span><span>${enabledItems.length}</span>`;
  const activeList = document.createElement("div");
  activeList.className = "profile-mods-col-list";

  if (enabledItems.length) {
    for (const item of enabledItems) activeList.appendChild(createInspectorItemRow(item, pid));
  } else {
    const hint = document.createElement("div");
    hint.className = "local-empty-hint";
    hint.textContent = "Нет включённых элементов";
    activeList.appendChild(hint);
  }
  activeCol.appendChild(activeHead);
  activeCol.appendChild(activeList);
  listEl.appendChild(activeCol);

  const disabledCol = document.createElement("div");
  disabledCol.className = "profile-mods-col is-disabled-block";
  const disabledHead = document.createElement("div");
  disabledHead.className = "profile-mods-col-header is-disabled";
  disabledHead.innerHTML = `<span>⏸ Выключенные</span><span>${disabledItems.length}</span>`;
  const disabledList = document.createElement("div");
  disabledList.className = "profile-mods-col-list";

  if (disabledItems.length) {
    for (const item of disabledItems) disabledList.appendChild(createInspectorItemRow(item, pid));
  } else {
    const hint = document.createElement("div");
    hint.className = "local-empty-hint";
    hint.textContent = "Выключенные элементы появятся здесь";
    disabledList.appendChild(hint);
  }
  disabledCol.appendChild(disabledHead);
  disabledCol.appendChild(disabledList);
  listEl.appendChild(disabledCol);
}


const delModal = document.getElementById("confirm-delete-modal");
document.getElementById("cancel-del-prof").onclick = () => {
  pendingDeleteProfileId = null;
  delModal.classList.remove("open");
};

function askDeleteProfile(profileId, profileName) {
  pendingDeleteProfileId = profileId;
  document.getElementById("del-confirm-text").textContent =
    `Сборка «${profileName}» и вся её папка на диске (моды, шейдеры, ресурспаки, конфигурации и миры) будут полностью удалены с ПК.`;
  delModal.classList.add("open");
}

document.getElementById("confirm-del-prof").onclick = async () => {
  if (!pendingDeleteProfileId) return;
  const btn = document.getElementById("confirm-del-prof");
  btn.disabled = true;
  btn.textContent = "Удаление...";
  try {
    appState = await invoke("delete_profile", { profileId: pendingDeleteProfileId });
    renderState();
  } catch (err) {
    showToast("Ошибка удаления: " + err, "error");
  } finally {
    btn.disabled = false;
    setBtnIco(btn, "trash", "Удалить навсегда");
    pendingDeleteProfileId = null;
    delModal.classList.remove("open");
  }
};

// --- Менеджер аккаунтов и авторизация Microsoft / Ely.by / Offline ---
const accModal = document.getElementById("account-modal");
let currentMsVerificationUrl = "https://www.microsoft.com/link";

function accountTypeLabel(type) {
  if (type === "microsoft") return "Microsoft • Лицензия";
  if (type === "elyby") return "Ely.by аккаунт";
  return "Offline профиль";
}

function accountTypeBadge(type) {
  if (type === "microsoft") return "MICROSOFT";
  if (type === "elyby") return "ELY.BY";
  return "OFFLINE";
}

function renderAccountsManager() {
  if (!appState) return;
  const list = document.getElementById("accounts-list");
  list.innerHTML = "";

  if (!appState.accounts.length) {
    const empty = document.createElement("div");
    empty.style.cssText = "padding:14px; text-align:center; font-size:12px; color:var(--text-muted); background:var(--soft-btn-bg); border-radius:12px;";
    empty.textContent = "Нет сохранённых аккаунтов. Добавьте Microsoft, Ely.by или Offline профиль ниже.";
    list.appendChild(empty);
    return;
  }

  for (const acc of appState.accounts) {
    const isActive = acc.id === appState.active_account_id;
    const row = document.createElement("div");
    row.className = "acc-row" + (isActive ? " active-acc" : "");

    const left = document.createElement("div");
    left.style.cssText = "display:flex; align-items:center; gap:10px; min-width:0; flex:1;";

    const ico = document.createElement("div");
    ico.className = "avatar-box";
    ico.style.cssText = "width:36px; height:36px; padding:0; overflow:hidden; flex-shrink:0;";
    ico.appendChild(createPixelHeadAvatar(acc.skin_url, 36, acc));

    const info = document.createElement("div");
    info.style.cssText = "min-width:0; display:flex; flex-direction:column; gap:3px;";
    const topLine = document.createElement("div");
    topLine.style.cssText = "display:flex; align-items:center; gap:6px; flex-wrap:wrap; min-width:0;";
    const nameEl = document.createElement("span");
    nameEl.style.cssText = "font-weight:800; font-size:14px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis;";
    nameEl.textContent = acc.username;
    const badge = document.createElement("span");
    badge.className = "titlebar-badge";
    badge.innerHTML = `${acc.account_type === "microsoft" ? voidSvg("shield") : acc.account_type === "elyby" ? voidSvg("globe") : voidSvg("gamepad")}<span>${escapeHtml(accountTypeBadge(acc.account_type))}</span>`;
    const uuidBtn = document.createElement("button");
    uuidBtn.type = "button";
    uuidBtn.className = "btn-soft";
    uuidBtn.style.cssText = "padding:2px 8px; font-size:10px;";
    uuidBtn.title = `Скопировать UUID: ${acc.uuid}`;
    uuidBtn.innerHTML = `${voidSvg("copy")}<span>UUID</span>`;
    uuidBtn.onclick = async (e) => {
      e.stopPropagation();
      try {
        await navigator.clipboard.writeText(acc.uuid);
        showToast("UUID скопирован в буфер обмена", "success");
      } catch (err) {}
    };
    topLine.appendChild(nameEl);
    topLine.appendChild(badge);
    topLine.appendChild(uuidBtn);

    info.appendChild(topLine);
    left.appendChild(ico);
    left.appendChild(info);

    const right = document.createElement("div");
    right.style.cssText = "display:flex; align-items:center; gap:6px; flex-shrink:0;";

    const selBtn = document.createElement("button");
    selBtn.className = isActive ? "btn-primary" : "btn-soft";
    selBtn.style.cssText = "padding:6px 12px; font-size:12px;";
    selBtn.innerHTML = isActive ? `${voidSvg("check")}<span>Активен</span>` : "Выбрать";
    selBtn.onclick = async () => {
      appState = await invoke("select_account", { accountId: acc.id });
      renderState();
      renderAccountsManager();
    };
    right.appendChild(selBtn);

    if (acc.account_type === "microsoft" || acc.account_type === "elyby") {
      const refBtn = document.createElement("button");
      refBtn.className = "btn-soft";
      refBtn.style.cssText = "padding:6px 10px; font-size:12px;";
      refBtn.title = acc.account_type === "elyby" ? "Обновить скин Ely.by" : "Обновить токен и скин Microsoft";
      refBtn.innerHTML = voidSvg("refresh");
      refBtn.onclick = async () => {
        refBtn.disabled = true;
        try {
          invalidateAccountSkinCache(acc.id);
          appState = await invoke("refresh_account", { accountId: acc.id });
          renderState();
          renderAccountsManager();
          showToast("Данные аккаунта обновлены", "success");
        } catch (err) {
          showToast(err, "error");
        } finally {
          refBtn.disabled = false;
        }
      };
      right.appendChild(refBtn);
    }

    const delBtn = document.createElement("button");
    delBtn.className = "btn-danger-soft";
    delBtn.style.cssText = "padding:6px 10px; font-size:12px;";
    delBtn.title = "Удалить аккаунт из списка";
    delBtn.innerHTML = voidSvg("trash");
    delBtn.onclick = async () => {
      appState = await invoke("delete_account", { accountId: acc.id });
      renderState();
      renderAccountsManager();
    };
    right.appendChild(delBtn);

    row.appendChild(left);
    row.appendChild(right);
    list.appendChild(row);
  }
}

function openAccountsManager() {
  renderAccountsManager();
  accModal.classList.add("open");
}

document.getElementById("open-account-modal").onclick = openAccountsManager;
document.getElementById("btn-switch-ely").onclick = openAccountsManager;
document.getElementById("close-acc-modal").onclick = () => {
  invoke("cancel_microsoft_auth").catch(() => {});
  document.getElementById("ms-device-box").style.display = "none";
  document.getElementById("btn-start-ms-auth").disabled = false;
  accModal.classList.remove("open");
};

document.querySelectorAll("[data-acc-tab]").forEach((btn) => {
  btn.onclick = () => {
    const target = btn.dataset.accTab;
    document.querySelectorAll("[data-acc-tab]").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    document.querySelectorAll(".acc-auth-pane").forEach((p) => {
      p.classList.toggle("active", p.id === `acc-pane-${target}`);
    });
  };
});

document.getElementById("btn-start-ms-auth").onclick = async () => {
  const startBtn = document.getElementById("btn-start-ms-auth");
  const box = document.getElementById("ms-device-box");
  const statusEl = document.getElementById("ms-auth-status");
  const customClientId = document.getElementById("ms-custom-client-id").value.trim() || null;

  startBtn.disabled = true;
  try {
    const info = await invoke("start_microsoft_auth", { customClientId });
    currentMsVerificationUrl = info.verification_uri || "https://www.microsoft.com/link";
    document.getElementById("ms-user-code").textContent = info.user_code;
    statusEl.textContent = "Ожидание подтверждения в браузере...";
    box.style.display = "flex";

    try {
      await navigator.clipboard.writeText(info.user_code);
      statusEl.textContent = "Код скопирован в буфер! Введите его в открывшейся странице Microsoft...";
    } catch (e) {}

    invoke("open_external_url", { url: currentMsVerificationUrl }).catch(() => {});

    appState = await invoke("finish_microsoft_auth", {
      deviceCode: info.device_code,
      clientId: info.client_id,
      interval: info.interval,
    });

    box.style.display = "none";
    startBtn.disabled = false;
    renderState();
    renderAccountsManager();
  } catch (err) {
    box.style.display = "none";
    startBtn.disabled = false;
    if (!String(err).includes("отменён")) {
      showToast("Ошибка входа Microsoft: " + err, "error");
    }
  }
};

document.getElementById("btn-copy-ms-code").onclick = async () => {
  const code = document.getElementById("ms-user-code").textContent.trim();
  try {
    await navigator.clipboard.writeText(code);
    const btn = document.getElementById("btn-copy-ms-code");
    setBtnIco(btn, "copy", "✓ Скопировано");
    setTimeout(() => { setBtnIco(btn, "copy", "Скопировать код"); }, 1800);
  } catch (e) {}
};

document.getElementById("btn-open-ms-url").onclick = () => {
  invoke("open_external_url", { url: currentMsVerificationUrl }).catch(() => {});
};

document.getElementById("btn-cancel-ms-auth").onclick = async () => {
  await invoke("cancel_microsoft_auth");
  document.getElementById("ms-device-box").style.display = "none";
  document.getElementById("btn-start-ms-auth").disabled = false;
};

document.getElementById("submit-ely").onclick = async () => {
  const login = document.getElementById("ely-login").value.trim();
  const password = document.getElementById("ely-pass").value;
  if (!login || !password) return;
  const btn = document.getElementById("submit-ely");
  btn.disabled = true;
  try {
    appState = await invoke("login_elyby", { login, password });
    document.getElementById("ely-pass").value = "";
    renderState();
    renderAccountsManager();
  } catch (err) {
    showToast(err, "error");
  } finally {
    btn.disabled = false;
  }
};

document.getElementById("submit-offline").onclick = async () => {
  const username = document.getElementById("offline-username").value.trim();
  if (!username) return;
  appState = await invoke("login_offline", { username });
  document.getElementById("offline-username").value = "";
  renderState();
  renderAccountsManager();
};

// --- Создание сборки и импорт .mrpack ---
const profModal = document.getElementById("profile-modal");
const mrpackOptionsModal = document.getElementById("mrpack-options-modal");
let pendingMrpackPath = null;

async function populateCopyOptionsSelect(selectEl, emptyLabel, preloadedIds = null) {
  const ids = preloadedIds ?? (await invoke("get_profiles_with_options").catch(() => []));
  const idSet = new Set(ids);
  const candidates = (appState?.profiles || [])
    .filter((p) => idSet.has(p.id))
    .sort((a, b) => {
      if (a.id === appState.active_profile_id) return -1;
      if (b.id === appState.active_profile_id) return 1;
      return 0;
    });

  selectEl.innerHTML = "";
  const defaultOpt = document.createElement("option");
  defaultOpt.value = "";
  defaultOpt.textContent = candidates.length > 0 ? emptyLabel : "Нет сборок с сохранённым options.txt";
  selectEl.appendChild(defaultOpt);
  selectEl.disabled = candidates.length === 0;

  for (const p of candidates) {
    const opt = document.createElement("option");
    opt.value = p.id;
    const isActive = p.id === appState.active_profile_id;
    opt.textContent = `${p.name} (MC ${p.mc_version})${isActive ? " — текущая" : ""}`;
    selectEl.appendChild(opt);
  }
  return candidates.length;
}

async function runMrpackImport(path, copyOptionsFrom) {
  const isZip = String(path || "").toLowerCase().endsWith(".zip");
  const label = isZip ? "Импорт CurseForge .zip" : "Импорт .mrpack";
  document.getElementById("progress-stage").textContent = isZip ? "Распаковка CurseForge..." : "Распаковка .mrpack...";
  document.getElementById("progress-fill").style.width = "50%";
  try {
    startMrpackInstallUi(null, label);
    appState = await invoke(isZip ? "import_curseforge_zip_cmd" : "import_mrpack", {
      path,
      copyOptionsFrom: copyOptionsFrom || null,
    });
    finishMrpackInstallUi(null);
    document.getElementById("progress-stage").textContent = "Сборка установлена!";
    document.getElementById("progress-fill").style.width = "100%";
    renderState();
    showToast("Сборка успешно импортирована", "success");
  } catch (err) {
    finishMrpackInstallUi(err);
    resetTopMrpackStatus();
    if (!isMrpackCancelMessage("Ошибка импорта: " + err)) showToast("Ошибка импорта: " + err, "error");
  }
}

let cachedMcVersions = null;

async function refreshCreateProfileMcVersions() {
  const sel = document.getElementById("prof-mc-select");
  const manualInp = document.getElementById("prof-mc");
  const showSnaps = document.getElementById("prof-show-snapshots")?.checked;
  if (!sel) return;

  if (!cachedMcVersions) {
    try {
      cachedMcVersions = await invoke("get_mc_versions");
    } catch (e) {
      cachedMcVersions = [];
    }
  }
  const filtered = (cachedMcVersions || []).filter((v) => showSnaps || v.version_type === "release");
  if (filtered.length > 0) {
    const prev = sel.value || manualInp?.value || "1.21.4";
    sel.innerHTML = "";
    for (const v of filtered.slice(0, 120)) {
      const opt = document.createElement("option");
      opt.value = v.id;
      opt.textContent = v.version_type === "release" ? v.id : `${v.id} (${v.version_type})`;
      sel.appendChild(opt);
    }
    if (filtered.some((v) => v.id === prev)) sel.value = prev;
    if (manualInp) manualInp.value = sel.value;
  }
  await refreshCreateProfileLoaderVersions();
}

async function refreshCreateProfileLoaderVersions() {
  const loader = document.getElementById("prof-loader")?.value || "fabric";
  const mcVersion = document.getElementById("prof-mc")?.value.trim() || "1.21.4";
  const wrap = document.getElementById("prof-loader-ver-wrap");
  const sel = document.getElementById("prof-loader-ver");
  if (!wrap || !sel) return;

  if (loader === "vanilla") {
    wrap.style.display = "none";
    sel.innerHTML = '<option value="">Не требуется</option>';
    return;
  }
  wrap.style.display = "flex";
  sel.innerHTML = '<option value="">Автоматически (рекомендуемая)</option>';
  try {
    const list = await invoke("get_loader_versions", { loader, mcVersion });
    for (const item of list || []) {
      const opt = document.createElement("option");
      opt.value = item.version;
      opt.textContent = item.stable ? item.version : `${item.version} (beta)`;
      sel.appendChild(opt);
    }
  } catch (e) {}
}

document.getElementById("prof-mc-select").onchange = (e) => {
  const manualInp = document.getElementById("prof-mc");
  if (manualInp) manualInp.value = e.target.value;
  refreshCreateProfileLoaderVersions();
};
document.getElementById("prof-mc").oninput = () => {
  refreshCreateProfileLoaderVersions();
};
document.getElementById("prof-show-snapshots").onchange = () => refreshCreateProfileMcVersions();
document.getElementById("prof-loader").onchange = () => refreshCreateProfileLoaderVersions();

document.getElementById("btn-new-profile").onclick = async () => {
  await populateCopyOptionsSelect(
    document.getElementById("prof-copy-options"),
    "Не переносить (стандартные)"
  );
  profModal.classList.add("open");
  refreshCreateProfileMcVersions();
};
document.getElementById("close-prof-modal").onclick = () => profModal.classList.remove("open");

document.getElementById("submit-prof").onclick = async () => {
  const name = document.getElementById("prof-name").value.trim() || "Новая сборка";
  const mcVersion = document.getElementById("prof-mc").value.trim() || document.getElementById("prof-mc-select")?.value || "1.21.4";
  const loader = document.getElementById("prof-loader").value;
  const loaderVersion = document.getElementById("prof-loader-ver")?.value || null;
  const copyOptionsFrom = document.getElementById("prof-copy-options").value || null;
  try {
    appState = await invoke("create_profile", {
      name,
      mcVersion,
      loader,
      loaderVersion,
      copyOptionsFrom,
    });
    profModal.classList.remove("open");
    renderState();
    showToast(`Сборка «${name}» создана`, "success");
  } catch (err) {
    showToast("Ошибка создания сборки: " + err, "error");
  }
};

document.getElementById("close-mrpack-options-modal").onclick = () => {
  pendingMrpackPath = null;
  mrpackOptionsModal.classList.remove("open");
};

document.getElementById("submit-mrpack-import").onclick = async () => {
  const path = pendingMrpackPath;
  const copyOptionsFrom = document.getElementById("mrpack-copy-options").value || null;
  pendingMrpackPath = null;
  mrpackOptionsModal.classList.remove("open");
  if (path) {
    await runMrpackImport(path, copyOptionsFrom);
  }
};

document.getElementById("btn-import-mrpack").onclick = async () => {
  const selected = await open({
    multiple: false,
    filters: [{ name: "Modpacks (.mrpack, CurseForge .zip)", extensions: ["mrpack", "zip"] }],
  });
  if (!selected) return;

  const idsWithOptions = await invoke("get_profiles_with_options").catch(() => []);
  if (idsWithOptions.length > 0) {
    pendingMrpackPath = selected;
    const fileName = String(selected).split(/[\\/]/).pop() || selected;
    document.getElementById("mrpack-file-label").textContent = `Файл: ${fileName}`;
    await populateCopyOptionsSelect(
      document.getElementById("mrpack-copy-options"),
      "Не переносить (из архива / стандартные)",
      idsWithOptions
    );
    mrpackOptionsModal.classList.add("open");
    return;
  }

  await runMrpackImport(selected, null);
};

// --- Modrinth поиск ---

let currentModHits = [];
let selectedModHit = null;
let selectedModDetails = null;
let selectedModVersions = [];
let selectedModActiveSource = null;
let manualDownloadInfo = null;
let modDetailSubtab = "desc";

function formatDownloads(num) {
  if (num >= 1000000) return (num / 1000000).toFixed(1) + "M";
  if (num >= 1000) return (num / 1000).toFixed(1) + "K";
  return String(num);
}

function formatModBytes(bytes) {
  if (!bytes || bytes <= 0) return "";
  if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(2) + " МБ";
  return Math.max(1, Math.round(bytes / 1024)) + " КБ";
}

function escapeHtml(str) {
  return String(str || "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function openModUrl(url) {
  invoke("open_external_url", { url }).catch(() => window.open(url, "_blank"));
}

function sanitizeModHtml(rawHtml) {
  const doc = new DOMParser().parseFromString(rawHtml, "text/html");
  const allowedTags = new Set([
    "P", "BR", "DIV", "CENTER", "SPAN",
    "H1", "H2", "H3", "H4", "H5", "H6",
    "STRONG", "B", "EM", "I", "U", "S", "DEL", "INS", "MARK", "SUB", "SUP",
    "UL", "OL", "LI",
    "A", "IMG",
    "BLOCKQUOTE", "PRE", "CODE", "HR",
    "TABLE", "THEAD", "TBODY", "TFOOT", "TR", "TH", "TD",
    "DETAILS", "SUMMARY"
  ]);

  function cleanNode(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      return document.createTextNode(node.textContent);
    }
    if (node.nodeType !== Node.ELEMENT_NODE) {
      return null;
    }

    const tag = node.tagName.toUpperCase();
    if (["SCRIPT", "STYLE", "IFRAME", "OBJECT", "EMBED", "FORM", "INPUT", "META", "LINK"].includes(tag)) {
      return null;
    }

    if (!allowedTags.has(tag)) {
      const frag = document.createDocumentFragment();
      for (const child of Array.from(node.childNodes)) {
        const cleaned = cleanNode(child);
        if (cleaned) frag.appendChild(cleaned);
      }
      return frag;
    }

    const el = document.createElement(tag === "CENTER" ? "div" : tag.toLowerCase());
    if (tag === "CENTER") {
      el.style.textAlign = "center";
    }

    const align = node.getAttribute("align");
    if (align && ["left", "center", "right", "justify"].includes(align.toLowerCase())) {
      el.style.textAlign = align.toLowerCase();
    }

    if (tag === "A") {
      const href = (node.getAttribute("href") || "").trim();
      if (/^https?:\/\//i.test(href)) {
        el.setAttribute("href", href);
        el.className = "mod-md-link";
      }
    } else if (tag === "IMG") {
      const src = (node.getAttribute("src") || "").trim();
      if (/^(https?:\/\/|data:image\/)/i.test(src)) {
        el.setAttribute("src", src);
        el.setAttribute("alt", node.getAttribute("alt") || "");
        el.setAttribute("loading", "lazy");
        el.className = "mod-md-img";
        const w = node.getAttribute("width");
        const h = node.getAttribute("height");
        if (w && /^\d+(px|%)?$/.test(w)) el.style.width = /^\d+$/.test(w) ? w + "px" : w;
        if (h && /^\d+(px|%)?$/.test(h)) el.style.height = /^\d+$/.test(h) ? h + "px" : h;
      } else {
        return null;
      }
    } else if (tag === "DETAILS" && node.hasAttribute("open")) {
      el.setAttribute("open", "");
    }

    for (const child of Array.from(node.childNodes)) {
      const cleaned = cleanNode(child);
      if (cleaned) el.appendChild(cleaned);
    }
    return el;
  }

  const out = document.createElement("div");
  for (const child of Array.from(doc.body.childNodes)) {
    const cleaned = cleanNode(child);
    if (cleaned) out.appendChild(cleaned);
  }
  return out.innerHTML;
}

function renderModrinthMarkdown(rawText) {
  if (!rawText) return "<p>Описание отсутствует.</p>";

  const tick = String.fromCharCode(96);
  const fence = tick + tick + tick;
  const codeRe = new RegExp(tick + "([^" + tick + "]+)" + tick, "g");

  let src = String(rawText)
    .replace(/\r\n/g, "\n")
    .replace(/<!--[\s\S]*?-->/g, "");

  const parts = src.split(fence);
  const codeBlocks = [];
  for (let i = 1; i < parts.length; i += 2) {
    let code = parts[i];
    const firstNl = code.indexOf("\n");
    if (firstNl !== -1 && firstNl < 20 && /^[a-zA-Z0-9_-]*$/.test(code.slice(0, firstNl).trim())) {
      code = code.slice(firstNl + 1);
    }
    if (code.endsWith("\n")) code = code.slice(0, -1);
    const idx = codeBlocks.length;
    codeBlocks.push("<pre class=\"mod-md-pre\"><code>" + escapeHtml(code) + "</code></pre>");
    parts[i] = "\n@@CODEBLOCK_" + idx + "@@\n";
  }
  src = parts.join("");

  const formatInlineMd = (line) => {
    let s = line;
    s = s.replace(
      /\[!\[([^\]]*)\]\((https?:\/\/[^)\s]+)\)\]\((https?:\/\/[^)\s]+)\)/g,
      "<a href=\"$3\"><img src=\"$2\" alt=\"$1\" /></a>"
    );
    s = s.replace(
      /!\[([^\]]*)\]\((https?:\/\/[^)\s]+)\)/g,
      "<img src=\"$2\" alt=\"$1\" />"
    );
    s = s.replace(
      /\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g,
      "<a href=\"$2\">$1</a>"
    );
    s = s.replace(codeRe, (_, code) => "<code>" + escapeHtml(code) + "</code>");
    s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    s = s.replace(/(^|[^*])\*([^*]+)\*(?!\*)/g, "$1<em>$2</em>");
    return s;
  };

  const lines = src.split("\n");
  const outLines = [];
  let inList = false;

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();

    if (/^@@CODEBLOCK_\d+@@$/.test(trimmed)) {
      if (inList) { outLines.push("</ul>"); inList = false; }
      outLines.push(trimmed);
      continue;
    }

    if (!trimmed) {
      if (inList) { outLines.push("</ul>"); inList = false; }
      continue;
    }

    if (trimmed === "---" || trimmed === "***" || trimmed === "___") {
      if (inList) { outLines.push("</ul>"); inList = false; }
      outLines.push("<hr />");
      continue;
    }

    const headingMatch = trimmed.match(/^(#{1,6})\s+(.*)$/);
    if (headingMatch) {
      if (inList) { outLines.push("</ul>"); inList = false; }
      const lvl = Math.min(4, Math.max(2, headingMatch[1].length + 1));
      outLines.push("<h" + lvl + ">" + formatInlineMd(headingMatch[2]) + "</h" + lvl + ">");
      continue;
    }

    if (trimmed.startsWith("> ")) {
      if (inList) { outLines.push("</ul>"); inList = false; }
      outLines.push("<blockquote>" + formatInlineMd(trimmed.slice(2)) + "</blockquote>");
      continue;
    }

    if (/^[-*+]\s+/.test(trimmed)) {
      if (!inList) { outLines.push("<ul>"); inList = true; }
      outLines.push("<li>" + formatInlineMd(trimmed.replace(/^[-*+]\s+/, "")) + "</li>");
      continue;
    }

    if (inList) { outLines.push("</ul>"); inList = false; }

    if (/^<\/?(div|center|p|h[1-6]|ul|ol|li|table|thead|tbody|tr|th|td|blockquote|pre|hr|br|details|summary|img|a)\b/i.test(trimmed)) {
      outLines.push(formatInlineMd(rawLine));
    } else {
      outLines.push("<p>" + formatInlineMd(rawLine) + "</p>");
    }
  }

  if (inList) outLines.push("</ul>");

  let combinedHtml = outLines.join("\n");
  combinedHtml = combinedHtml.replace(/@@CODEBLOCK_(\d+)@@/g, (_, i) => codeBlocks[Number(i)] || "");

  return sanitizeModHtml(combinedHtml);
}

function sideLabel(val) {
  if (val === "required") return "Обязателен";
  if (val === "optional") return "Опционально";
  if (val === "unsupported") return "Не поддерживается";
  return "";
}


let mrpackToastPos = { left: null, top: null };
let mrpackToastDragInitialized = false;
let mrpackToastDrag = { el: null, offsetX: 0, offsetY: 0 };

function isMrpackCancelMessage(err) {
  const text = String(err || "").toLowerCase();
  return mrpackInstallState.cancelling
    || text.includes("отменена пользователем")
    || text.includes("установка отменена");
}

let mrpackInstallState = {
  active: false,
  projectId: null,
  packTitle: "",
  stage: "",
  message: "",
  current: 0,
  total: 0,
  percent: 0,
  error: false,
  cancelling: false,
  hideTimer: null
};

function resetTopMrpackStatus() {
  const stage = document.getElementById("progress-stage");
  if (stage && stage.textContent && stage.textContent.includes(".mrpack...")) {
    stage.textContent = "Готов к запуску";
  }
}

async function cancelMrpackInstall() {
  if (!mrpackInstallState.active || mrpackInstallState.cancelling) return;
  mrpackInstallState.cancelling = true;
  mrpackInstallState.error = true;
  mrpackInstallState.message = "Остановка загрузки...";
  resetTopMrpackStatus();
  renderMrpackProgressWidgets();
  if (mrpackInstallState.hideTimer) clearTimeout(mrpackInstallState.hideTimer);
  mrpackInstallState.hideTimer = setTimeout(() => {
    if (mrpackInstallState.cancelling) {
      mrpackInstallState.active = false;
      renderMrpackProgressWidgets();
      renderModDetailPane();
    }
  }, 2200);
  try {
    await invoke("cancel_mrpack_install");
  } catch (err) {
    console.error("Ошибка вызова cancel_mrpack_install:", err);
  }
}

function clampMrpackToastPosition(toast) {
  if (!toast || mrpackToastPos.left === null || mrpackToastPos.top === null) return;
  const rect = toast.getBoundingClientRect();
  const maxLeft = Math.max(8, window.innerWidth - rect.width - 8);
  const maxTop = Math.max(8, window.innerHeight - rect.height - 8);
  mrpackToastPos.left = Math.min(Math.max(8, mrpackToastPos.left), maxLeft);
  mrpackToastPos.top = Math.min(Math.max(8, mrpackToastPos.top), maxTop);
  toast.style.right = "auto";
  toast.style.bottom = "auto";
  toast.style.left = mrpackToastPos.left + "px";
  toast.style.top = mrpackToastPos.top + "px";
}

function attachMrpackToastDrag(toast) {
  if (!toast || toast.dataset.dragBound === "1") return;
  toast.dataset.dragBound = "1";

  toast.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    if (e.target && e.target.closest("button")) return;
    const rect = toast.getBoundingClientRect();
    mrpackToastDrag.offsetX = e.clientX - rect.left;
    mrpackToastDrag.offsetY = e.clientY - rect.top;
    mrpackToastPos.left = rect.left;
    mrpackToastPos.top = rect.top;
    toast.style.right = "auto";
    toast.style.bottom = "auto";
    toast.style.left = rect.left + "px";
    toast.style.top = rect.top + "px";
    mrpackToastDrag.el = toast;
    toast.classList.add("is-dragging");
  });

  // Глобальные обработчики регистрируются один раз и работают с текущим перетаскиваемым тостом.
  if (!mrpackToastDragInitialized) {
    mrpackToastDragInitialized = true;
    window.addEventListener("pointermove", (e) => {
      const t = mrpackToastDrag.el;
      if (!t) return;
      const rect = t.getBoundingClientRect();
      const maxLeft = Math.max(8, window.innerWidth - rect.width - 8);
      const maxTop = Math.max(8, window.innerHeight - rect.height - 8);
      const nextLeft = Math.min(Math.max(8, e.clientX - mrpackToastDrag.offsetX), maxLeft);
      const nextTop = Math.min(Math.max(8, e.clientY - mrpackToastDrag.offsetY), maxTop);
      mrpackToastPos.left = nextLeft;
      mrpackToastPos.top = nextTop;
      t.style.left = nextLeft + "px";
      t.style.top = nextTop + "px";
    });
    window.addEventListener("pointerup", () => {
      const t = mrpackToastDrag.el;
      if (!t) return;
      mrpackToastDrag.el = null;
      t.classList.remove("is-dragging");
    });
    window.addEventListener("resize", () => {
      const activeToast = document.getElementById("mrpack-floating-toast");
      if (activeToast) clampMrpackToastPosition(activeToast);
    });
  }
}

function ensureProgressBoxStructure(container) {
  if (container.dataset.structured === "1") return;
  container.dataset.structured = "1";
  container.innerHTML = "";

  const top = document.createElement("div");
  top.className = "mrpack-progress-top";

  const titleSpan = document.createElement("span");
  titleSpan.className = "mrpack-progress-title";

  const rightBox = document.createElement("div");
  rightBox.className = "mrpack-progress-right";

  const pctSpan = document.createElement("span");
  pctSpan.className = "mrpack-progress-pct";

  const cancelBtn = document.createElement("button");
  cancelBtn.type = "button";
  cancelBtn.className = "mrpack-cancel-btn";
  cancelBtn.textContent = "✕ Отмена";
  cancelBtn.onpointerdown = (e) => { e.stopPropagation(); };
  cancelBtn.onclick = (e) => {
    e.stopPropagation();
    cancelMrpackInstall();
  };

  rightBox.appendChild(pctSpan);
  rightBox.appendChild(cancelBtn);
  top.appendChild(titleSpan);
  top.appendChild(rightBox);

  const track = document.createElement("div");
  track.className = "mrpack-progress-track";
  const fill = document.createElement("div");
  fill.className = "mrpack-progress-fill";
  track.appendChild(fill);

  const sub = document.createElement("div");
  sub.className = "mrpack-progress-sub";

  container.appendChild(top);
  container.appendChild(track);
  container.appendChild(sub);
}

function updateProgressBoxContent(container) {
  ensureProgressBoxStructure(container);

  const countPart = mrpackInstallState.total > 0
    ? mrpackInstallState.current + " / " + mrpackInstallState.total + " • "
    : mrpackInstallState.current > 0
      ? "Файлов: " + mrpackInstallState.current + " • "
      : "";

  const stageLabel = mrpackInstallState.error
    ? (mrpackInstallState.cancelling ? "Установка отменена" : "Ошибка установки сборки")
    : mrpackInstallState.percent >= 100
      ? "✓ Сборка установлена"
      : "📦 " + (mrpackInstallState.packTitle || "Установка сборки");

  const titleEl = container.querySelector(".mrpack-progress-title");
  const pctEl = container.querySelector(".mrpack-progress-pct");
  const fillEl = container.querySelector(".mrpack-progress-fill");
  const subEl = container.querySelector(".mrpack-progress-sub");
  const cancelBtn = container.querySelector(".mrpack-cancel-btn");

  if (titleEl) titleEl.textContent = stageLabel;
  if (pctEl) pctEl.textContent = countPart + mrpackInstallState.percent + "%";
  if (fillEl) fillEl.style.width = mrpackInstallState.percent + "%";
  if (subEl) subEl.textContent = mrpackInstallState.message || "Подготовка...";

  if (cancelBtn) {
    const finished = mrpackInstallState.error || mrpackInstallState.percent >= 100;
    cancelBtn.style.display = finished ? "none" : "inline-block";
    cancelBtn.disabled = mrpackInstallState.cancelling;
    cancelBtn.textContent = mrpackInstallState.cancelling ? "Отмена..." : "✕ Отмена";
  }
}

function renderMrpackProgressWidgets() {
  let toast = document.getElementById("mrpack-floating-toast");
  if (!mrpackInstallState.active) {
    if (toast) {
      if (mrpackToastDrag.el === toast) mrpackToastDrag.el = null;
      toast.remove();
    }
    const inlineBox = document.getElementById("mrpack-inline-progress");
    if (inlineBox) inlineBox.remove();
    return;
  }

  if (!toast) {
    toast = document.createElement("div");
    toast.id = "mrpack-floating-toast";
    toast.className = "mrpack-floating-toast";
    toast.title = "Перетащите, чтобы переместить панель прогресса";
    document.body.appendChild(toast);
    attachMrpackToastDrag(toast);
    if (mrpackToastPos.left !== null && mrpackToastPos.top !== null) {
      toast.style.right = "auto";
      toast.style.bottom = "auto";
      toast.style.left = mrpackToastPos.left + "px";
      toast.style.top = mrpackToastPos.top + "px";
      clampMrpackToastPosition(toast);
    }
  }
  toast.className = "mrpack-floating-toast"
    + (toast.classList.contains("is-dragging") ? " is-dragging" : "")
    + (mrpackInstallState.error ? " is-error" : "");
  updateProgressBoxContent(toast);

  const inlineBox = document.getElementById("mrpack-inline-progress");
  if (inlineBox) {
    inlineBox.className = "mrpack-progress-box" + (mrpackInstallState.error ? " is-error" : "");
    updateProgressBoxContent(inlineBox);
  }
}

function startMrpackInstallUi(projectId, packTitle) {
  if (mrpackInstallState.hideTimer) clearTimeout(mrpackInstallState.hideTimer);
  mrpackInstallState = {
    active: true,
    projectId,
    packTitle,
    stage: "fetch",
    message: "Подключение к серверу...",
    current: 0,
    total: 0,
    percent: 3,
    error: false,
    cancelling: false,
    hideTimer: null
  };
  renderModDetailPane();
  renderMrpackProgressWidgets();
}

function finishMrpackInstallUi(errMsg) {
  if (mrpackInstallState.hideTimer) clearTimeout(mrpackInstallState.hideTimer);
  resetTopMrpackStatus();

  if (errMsg) {
    const errText = String(errMsg);
    const wasCancelled = mrpackInstallState.cancelling || errText.toLowerCase().includes("отменена");
    mrpackInstallState.cancelling = wasCancelled;
    mrpackInstallState.error = true;
    mrpackInstallState.message = wasCancelled ? "Загрузка прервана пользователем" : errText;
    renderMrpackProgressWidgets();
    mrpackInstallState.hideTimer = setTimeout(() => {
      mrpackInstallState.active = false;
      renderMrpackProgressWidgets();
      renderModDetailPane();
    }, wasCancelled ? 2000 : 5500);
  } else {
    mrpackInstallState.percent = 100;
    mrpackInstallState.message = "Сборка готова и выбрана активной!";
    renderMrpackProgressWidgets();
    mrpackInstallState.hideTimer = setTimeout(() => {
      mrpackInstallState.active = false;
      renderMrpackProgressWidgets();
      renderModDetailPane();
    }, 3000);
  }
}

if (window.__TAURI__ && window.__TAURI__.event && window.__TAURI__.event.listen) {
  window.__TAURI__.event.listen("mrpack-install-progress", (event) => {
    const p = event.payload;
    if (!p || mrpackInstallState.cancelling) return;
    if (p.stage === "done" || p.percent >= 100) {
      if (!mrpackInstallState.active || mrpackInstallState.cancelling) return;
      mrpackInstallState.error = false;
      mrpackInstallState.stage = "done";
      mrpackInstallState.message = p.message || "Сборка успешно установлена!";
      mrpackInstallState.current = p.current || mrpackInstallState.total;
      mrpackInstallState.total = p.total || mrpackInstallState.total;
      mrpackInstallState.percent = 100;
      resetTopMrpackStatus();
      renderMrpackProgressWidgets();
      if (mrpackInstallState.hideTimer) clearTimeout(mrpackInstallState.hideTimer);
      mrpackInstallState.hideTimer = setTimeout(() => {
        mrpackInstallState.active = false;
        renderMrpackProgressWidgets();
        renderModDetailPane();
      }, 3000);
      return;
    }
    mrpackInstallState.active = true;
    mrpackInstallState.error = false;
    mrpackInstallState.stage = p.stage || mrpackInstallState.stage;
    mrpackInstallState.message = p.message || mrpackInstallState.message;
    mrpackInstallState.current = p.current || 0;
    mrpackInstallState.total = p.total || 0;
    mrpackInstallState.percent = Math.max(mrpackInstallState.percent, p.percent || 0);
    renderMrpackProgressWidgets();
  });
}

function renderModDetailPane() {
  const pane = document.getElementById("modrinth-detail-pane");
  if (!selectedModHit) {
    pane.innerHTML = '<div class="mod-detail-empty">Выберите мод из списка слева, чтобы открыть его страницу с описанием и версиями.</div>';
    return;
  }

  const activeSource = selectedModActiveSource || selectedModHit.sources?.[0] || {
    provider: selectedModHit.primary_provider || "modrinth",
    project_id: selectedModHit.primary_id || selectedModHit.project_id,
    slug: selectedModHit.slug,
    url: "",
  };
  const activeProv = activeSource.provider;
  const activeProjId = activeSource.project_id;
  const projectType = document.getElementById("modrinth-type").value;
  const fallbackEmoji = projectType === "shader" ? "✨"
    : projectType === "resourcepack" ? "🎨"
    : projectType === "modpack" ? "📦" : "🧩";

  const d = selectedModDetails;
  const title = d ? d.title : selectedModHit.title;
  const author = selectedModHit.author;
  const downloads = d ? d.downloads : selectedModHit.downloads;
  const followers = d ? d.followers : 0;
  const iconUrl = (d && d.icon_url) || selectedModHit.icon_url;
  const categories = d && d.categories ? d.categories : [];
  const slug = (d && d.slug) || activeSource.slug || selectedModHit.slug;
  const resolvedType = (d && d.project_type) || projectType;
  const webUrl = (d && d.web_url) || activeSource.url || ("https://modrinth.com/" + resolvedType + "/" + slug);

  pane.innerHTML = "";

  const header = document.createElement("div");
  header.className = "mod-detail-header";

  const leftHead = document.createElement("div");
  leftHead.style.cssText = "display:flex; gap:14px; align-items:flex-start; min-width:0; flex:1;";

  if (iconUrl) {
    const img = document.createElement("img");
    img.className = "mod-detail-icon";
    img.src = iconUrl;
    img.alt = title;
    img.onerror = () => {
      const fb = document.createElement("div");
      fb.className = "mod-detail-icon-fallback";
      fb.textContent = fallbackEmoji;
      img.replaceWith(fb);
    };
    leftHead.appendChild(img);
  } else {
    const fb = document.createElement("div");
    fb.className = "mod-detail-icon-fallback";
    fb.textContent = fallbackEmoji;
    leftHead.appendChild(fb);
  }

  const infoCol = document.createElement("div");
  infoCol.style.cssText = "display:flex; flex-direction:column; gap:5px; min-width:0; flex:1;";

  const titleEl = document.createElement("h2");
  titleEl.style.cssText = "font-size:20px; font-weight:800; line-height:1.2; color:var(--text-main);";
  titleEl.textContent = title;

  const metaEl = document.createElement("div");
  metaEl.style.cssText = "font-size:12px; color:var(--text-muted); display:flex; gap:10px; flex-wrap:wrap; align-items:center;";
  metaEl.innerHTML = "<span>Автор: <b>" + escapeHtml(author) + "</b></span>" +
    "<span>• ⬇ " + formatDownloads(downloads) + "</span>" +
    (followers ? "<span>• ❤️ " + formatDownloads(followers) + "</span>" : "");

  const tagsRow = document.createElement("div");
  tagsRow.style.cssText = "display:flex; gap:6px; flex-wrap:wrap; margin-top:2px;";
  if (selectedModHit.sources && selectedModHit.sources.length > 0) {
    for (const src of selectedModHit.sources) {
      const srcBtn = document.createElement("button");
      srcBtn.type = "button";
      srcBtn.className = src.provider === "curseforge" ? "provider-badge-cf" : "provider-badge-mr";
      srcBtn.style.cursor = "pointer";
      srcBtn.style.outline = src.provider === activeProv ? "2px solid var(--accent)" : "none";
      srcBtn.textContent = src.provider === "curseforge" ? "CF (CurseForge)" : "MR (Modrinth)";
      srcBtn.onclick = () => {
        if (src.provider !== activeProv) {
          selectModrinthProject(selectedModHit, src);
        }
      };
      tagsRow.appendChild(srcBtn);
    }
  }
  if (d && d.client_side && d.client_side !== "unknown") {
    const cTag = document.createElement("span");
    cTag.className = "titlebar-badge";
    cTag.textContent = "Клиент: " + sideLabel(d.client_side);
    tagsRow.appendChild(cTag);
  }
  if (d && d.server_side && d.server_side !== "unknown") {
    const sTag = document.createElement("span");
    sTag.className = "titlebar-badge";
    sTag.textContent = "Сервер: " + sideLabel(d.server_side);
    tagsRow.appendChild(sTag);
  }
  for (const cat of categories.slice(0, 6)) {
    const badge = document.createElement("span");
    badge.className = "titlebar-badge";
    badge.textContent = cat;
    tagsRow.appendChild(badge);
  }

  infoCol.appendChild(titleEl);
  infoCol.appendChild(metaEl);
  if (tagsRow.children.length) infoCol.appendChild(tagsRow);
  leftHead.appendChild(infoCol);

  const actionsCol = document.createElement("div");
  actionsCol.style.cssText = "display:flex; flex-direction:column; gap:8px; flex-shrink:0; align-items:flex-end;";

  const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
  const isThisPackInstalling = resolvedType === "modpack" && mrpackInstallState.active && !mrpackInstallState.error && mrpackInstallState.projectId === activeProjId;
  const installedItem = resolvedType !== "modpack" ? installedItemsByProject.get(activeProjId) : null;
  const isAlreadyInstalled = resolvedType !== "modpack" && (installedProjectIds.has(activeProjId) || Boolean(installedItem));
  const latestVer = selectedModVersions && selectedModVersions.length > 0 ? selectedModVersions[0] : null;
  const isManualOnly = Boolean(manualDownloadInfo || (latestVer && latestVer.manual_download));
  const hasModUpdate = Boolean(
    isAlreadyInstalled &&
    latestVer &&
    installedItem?.version_id &&
    installedItem.version_id !== latestVer.id
  );

  const primaryRow = document.createElement("div");
  primaryRow.style.cssText = "display:flex; align-items:center; gap:6px; flex-wrap:wrap; justify-content:flex-end;";

  const installBtn = document.createElement("button");
  installBtn.className = isAlreadyInstalled && !hasModUpdate && !isManualOnly ? "btn-soft" : "btn-primary";
  installBtn.disabled = isThisPackInstalling;

  const triggerInstallOrUpdate = async (btnEl, forcedVerId = null) => {
    if (resolvedType !== "modpack" && !activeProf) return;
    btnEl.disabled = true;
    const prevHtml = btnEl.innerHTML;
    btnEl.textContent = "Загрузка...";
    try {
      if (resolvedType === "modpack") {
        startMrpackInstallUi(activeProjId, title);
        const cmd = activeProv === "curseforge" ? "install_curseforge_modpack_cmd" : "install_modrinth_modpack_cmd";
        appState = await invoke(cmd, {
          projectId: activeProjId,
          versionId: forcedVerId,
        });
        finishMrpackInstallUi(null);
        renderState();
        btnEl.textContent = "✓ Сборка создана";
        showToast(`Сборка «${title}» установлена`, "success");
      } else {
        const outcome = await invoke("install_provider_content_cmd", {
          provider: activeProv,
          profileId: activeProf.id,
          projectId: activeProjId,
          versionId: forcedVerId,
          projectType: resolvedType,
        });
        if (outcome?.status === "manual_browser_download") {
          manualDownloadInfo = outcome;
          btnEl.disabled = false;
          openModUrl(outcome.file_page_url);
          renderModDetailPane();
          showToast("Автор запретил автозагрузку на CurseForge — открыт браузер. После скачивания .jar лаунчер предложит перенести его.", "warn", 6500);
        } else {
          const fname = outcome?.filename || "файл";
          installedProjectIds.add(activeProjId);
          await refreshInstalledProjectIds(activeProf.id);
          refreshProfileTelemetry(activeProf);
          renderModDetailPane();
          showToast(`Установлено: ${fname}`, "success");
          const rowEl = document.querySelector(`.mod-list-item[data-project-id="${selectedModHit.canonical_key}"]`);
          if (rowEl && !rowEl.querySelector(".installed-badge")) {
            const b = document.createElement("span");
            b.className = "installed-badge";
            b.textContent = "✓ Установлено";
            rowEl.querySelector(".mod-meta div")?.appendChild(b);
          }
        }
      }
    } catch (e) {
      const cancelled = String(e).toLowerCase().includes("отмен");
      if (resolvedType === "modpack") finishMrpackInstallUi(e);
      btnEl.disabled = false;
      btnEl.innerHTML = prevHtml;
      if (!cancelled) showToast(e, "error");
    }
  };

  if (isThisPackInstalling) {
    installBtn.textContent = "Установка...";
    primaryRow.appendChild(installBtn);
  } else if (resolvedType === "modpack") {
    installBtn.innerHTML = `${voidSvg("download")}<span>Установить сборку</span>`;
    installBtn.onclick = () => triggerInstallOrUpdate(installBtn, null);
    primaryRow.appendChild(installBtn);
  } else if (isManualOnly) {
    installBtn.innerHTML = `${voidSvg("external")}<span>Скачать в браузере</span>`;
    installBtn.onclick = () => {
      if (manualDownloadInfo?.file_page_url) openModUrl(manualDownloadInfo.file_page_url);
      else if (latestVer?.file_page_url) openModUrl(latestVer.file_page_url);
      else triggerInstallOrUpdate(installBtn, null);
    };
    primaryRow.appendChild(installBtn);
    if (activeProf) {
      const openModsBtn = document.createElement("button");
      openModsBtn.type = "button";
      openModsBtn.className = "btn-soft";
      openModsBtn.title = "Открыть папку mods/ активного профиля";
      openModsBtn.innerHTML = `${voidSvg("folder")}<span>Папка mods/</span>`;
      openModsBtn.onclick = () => invoke("open_profile_folder", { profileId: activeProf.id, subfolder: "mods" });
      primaryRow.appendChild(openModsBtn);
    }
  } else if (hasModUpdate) {
    installBtn.innerHTML = `${voidSvg("download")}<span>Обновить → v${escapeHtml(latestVer.version_number)}</span>`;
    installBtn.onclick = () => triggerInstallOrUpdate(installBtn, latestVer.id);
    primaryRow.appendChild(installBtn);
  } else if (isAlreadyInstalled) {
    const statusPill = document.createElement("span");
    statusPill.className = "installed-status-pill";
    statusPill.innerHTML = `${voidSvg("check")}<span>Установлено</span>`;
    primaryRow.appendChild(statusPill);

    const reinstallBtn = document.createElement("button");
    reinstallBtn.type = "button";
    reinstallBtn.className = "btn-soft";
    reinstallBtn.style.padding = "8px 10px";
    reinstallBtn.title = "Переустановить";
    reinstallBtn.innerHTML = voidSvg("refresh");
    reinstallBtn.onclick = () => triggerInstallOrUpdate(reinstallBtn, null);
    primaryRow.appendChild(reinstallBtn);
  } else {
    installBtn.innerHTML = `${voidSvg("download")}<span>Установить</span>`;
    installBtn.onclick = () => triggerInstallOrUpdate(installBtn, null);
    primaryRow.appendChild(installBtn);
  }

  if (isAlreadyInstalled && installedItem && activeProf) {
    const delModBtn = document.createElement("button");
    delModBtn.type = "button";
    delModBtn.className = "btn-danger-soft";
    delModBtn.style.padding = "8px 10px";
    delModBtn.title = "Удалить из активной сборки";
    delModBtn.innerHTML = voidSvg("trash");
    delModBtn.onclick = async () => {
      delModBtn.disabled = true;
      try {
        await invoke("delete_profile_item", {
          profileId: activeProf.id,
          category: installedItem.category || resolvedType,
          filename: installedItem.filename,
        });
        installedProjectIds.delete(activeProjId);
        installedItemsByProject.delete(activeProjId);
        refreshProfileTelemetry(activeProf);
        renderModDetailPane();
        const rowEl = document.querySelector(`.mod-list-item[data-project-id="${selectedModHit.canonical_key}"]`);
        rowEl?.querySelector(".installed-badge")?.remove();
        showToast(`Удалено: ${installedItem.filename}`, "info");
      } catch (err) {
        delModBtn.disabled = false;
        showToast("Ошибка удаления: " + err, "error");
      }
    };
    primaryRow.appendChild(delModBtn);
  }

  const webBtn = document.createElement("button");
  webBtn.className = "btn-soft";
  webBtn.innerHTML = `${voidSvg("external")}<span>${activeProv === "curseforge" ? "Открыть CurseForge" : "Открыть Modrinth"}</span>`;
  webBtn.onclick = () => openModUrl(webUrl);

  actionsCol.appendChild(primaryRow);
  actionsCol.appendChild(webBtn);

  header.appendChild(leftHead);
  header.appendChild(actionsCol);
  pane.appendChild(header);

  if (manualDownloadInfo) {
    const manBox = document.createElement("div");
    manBox.className = "manual-dl-banner";
    manBox.innerHTML = `
      <div><b>Требуется ручное скачивание с CurseForge:</b> автор мода <b>${escapeHtml(manualDownloadInfo.project_title)}</b> ограничил API-загрузку.</div>
      <div>Скачайте <code>${escapeHtml(manualDownloadInfo.filename)}</code> в браузере — Void Launcher отслеживает папку <b>Downloads</b> и предложит перенести файл в <code>mods/</code>.</div>
    `;
    const manBtn = document.createElement("button");
    manBtn.className = "btn-soft";
    manBtn.style.alignSelf = "flex-start";
    manBtn.innerHTML = `${voidSvg("external")}<span>Открыть страницу файла ещё раз</span>`;
    manBtn.onclick = () => openModUrl(manualDownloadInfo.file_page_url);
    manBox.appendChild(manBtn);
    pane.appendChild(manBox);
  }

  if (mrpackInstallState.active && mrpackInstallState.projectId === activeProjId) {
    const inlineBox = document.createElement("div");
    inlineBox.id = "mrpack-inline-progress";
    inlineBox.className = "mrpack-progress-box" + (mrpackInstallState.error ? " is-error" : "");
    updateProgressBoxContent(inlineBox);
    pane.appendChild(inlineBox);
  }

  const subtabs = document.createElement("div");
  subtabs.className = "mod-detail-tabs";

  const descTabBtn = document.createElement("button");
  descTabBtn.className = "insp-tab" + (modDetailSubtab === "desc" ? " active" : "");
  descTabBtn.innerHTML = `${voidSvg("fileText")}<span>Описание</span>`;
  descTabBtn.onclick = () => {
    modDetailSubtab = "desc";
    renderModDetailPane();
  };

  const verTabBtn = document.createElement("button");
  verTabBtn.className = "insp-tab" + (modDetailSubtab === "versions" ? " active" : "");
  verTabBtn.innerHTML = `${voidSvg("tag")}<span>${d ? "Версии (" + selectedModVersions.length + ")" : "Версии (...)"}</span>`;
  verTabBtn.onclick = () => {
    modDetailSubtab = "versions";
    renderModDetailPane();
  };

  subtabs.appendChild(descTabBtn);
  subtabs.appendChild(verTabBtn);
  pane.appendChild(subtabs);

  const bodyArea = document.createElement("div");
  bodyArea.className = "mod-detail-scroll";

  if (!d) {
    bodyArea.innerHTML = '<p style="color:var(--text-muted); margin-bottom:10px;">' + escapeHtml(selectedModHit.description) + '</p><div style="color:var(--accent-deep); font-weight:700; font-size:13px;">Загрузка полной страницы и списка версий с ' + (activeProv === "curseforge" ? "CurseForge" : "Modrinth") + '...</div>';
    pane.appendChild(bodyArea);
    return;
  }

  if (modDetailSubtab === "desc") {
    if (d.gallery && d.gallery.length > 0) {
      const gal = document.createElement("div");
      gal.className = "mod-gallery-strip";
      for (const item of d.gallery.slice(0, 6)) {
        const gImg = document.createElement("img");
        gImg.className = "mod-gallery-thumb";
        gImg.src = item.url;
        gImg.alt = item.title || title;
        gImg.title = item.title || "Открыть изображение";
        gImg.loading = "lazy";
        gImg.onclick = () => openGalleryLightbox(item.url, item.title || title);
        gal.appendChild(gImg);
      }
      bodyArea.appendChild(gal);
    }

    const mdWrap = document.createElement("div");
    mdWrap.className = "mod-detail-body";
    mdWrap.innerHTML = activeProv === "curseforge"
      ? sanitizeModHtml(d.body || d.description || "<p>Описание отсутствует.</p>")
      : renderModrinthMarkdown(d.body || d.description);
    mdWrap.querySelectorAll("a.mod-md-link").forEach((a) => {
      a.onclick = (e) => {
        e.preventDefault();
        const href = a.getAttribute("href");
        if (href) openModUrl(href);
      };
    });
    bodyArea.appendChild(mdWrap);
  } else {
    const activeProf = appState.profiles.find((p) => p.id === appState.active_profile_id);
    const compatMode = document.getElementById("modrinth-compat")?.value || "profile";
    if (!selectedModVersions.length) {
      const noVer = document.createElement("div");
      noVer.style.cssText = "padding:20px; text-align:center; color:var(--text-muted); font-size:13px;";
      if (resolvedType === "modpack") {
        noVer.textContent = "Версии для этой сборки не найдены.";
      } else if (compatMode === "any" || !activeProf) {
        noVer.textContent = "Версии для этого проекта не найдены.";
      } else {
        noVer.textContent = "Нет совместимых версий для Minecraft " + activeProf.mc_version + " (" + activeProf.loader.toUpperCase() + ").";
      }
      bodyArea.appendChild(noVer);
    } else {
      const verList = document.createElement("div");
      verList.className = "mod-versions-list";
      for (const v of selectedModVersions) {
        const vRow = document.createElement("div");
        vRow.className = "mod-version-row";

        const vLeft = document.createElement("div");
        vLeft.style.cssText = "min-width:0; flex:1;";

        const vTop = document.createElement("div");
        vTop.style.cssText = "display:flex; align-items:center; gap:8px; flex-wrap:wrap;";

        const typeBadge = document.createElement("span");
        typeBadge.className = "ver-type-badge ver-" + v.version_type;
        typeBadge.textContent = v.version_type.toUpperCase();

        const vTitle = document.createElement("span");
        vTitle.style.cssText = "font-weight:800; font-size:13px; color:var(--text-main);";
        vTitle.textContent = v.name || v.version_number;

        vTop.appendChild(typeBadge);
        vTop.appendChild(vTitle);

        const vSub = document.createElement("div");
        vSub.style.cssText = "font-size:11px; color:var(--text-muted); margin-top:4px;";
        const dateStr = v.date_published ? v.date_published.slice(0, 10) : "";
        const sizeStr = formatModBytes(v.size_bytes);
        vSub.textContent = "v" + v.version_number + " • MC: " + v.game_versions.slice(0, 4).join(", ") +
          (sizeStr ? " • " + sizeStr : "") +
          (dateStr ? " • " + dateStr : "");

        vLeft.appendChild(vTop);
        vLeft.appendChild(vSub);

        const vBtn = document.createElement("button");
        vBtn.className = "btn-soft";
        vBtn.style.flexShrink = "0";
        vBtn.innerHTML = v.manual_download ? `${voidSvg("external")}<span>В браузер</span>` : `${voidSvg("download")}<span>Установить</span>`;
        vBtn.onclick = async () => {
          vBtn.disabled = true;
          vBtn.textContent = "Загрузка...";
          try {
            if (resolvedType === "modpack") {
              startMrpackInstallUi(activeProjId, title);
              const cmd = activeProv === "curseforge" ? "install_curseforge_modpack_cmd" : "install_modrinth_modpack_cmd";
              appState = await invoke(cmd, {
                projectId: activeProjId,
                versionId: v.id,
              });
              finishMrpackInstallUi(null);
              renderState();
              vBtn.textContent = "✓ Установлено";
              showToast(`Сборка «${title}» установлена`, "success");
            } else {
              const outcome = await invoke("install_provider_content_cmd", {
                provider: activeProv,
                profileId: activeProf.id,
                projectId: activeProjId,
                versionId: v.id,
                projectType: resolvedType,
              });
              if (outcome?.status === "manual_browser_download") {
                manualDownloadInfo = outcome;
                vBtn.disabled = false;
                vBtn.textContent = "В браузер";
                openModUrl(outcome.file_page_url);
                renderModDetailPane();
                showToast("Автор запретил автозагрузку на CurseForge — открыт браузер.", "warn", 5500);
              } else {
                const fname = outcome?.filename || v.filename;
                installedProjectIds.add(activeProjId);
                vBtn.textContent = "✓ Установлено";
                showToast(`Установлено: ${fname}`, "success");
              }
            }
          } catch (err) {
            const cancelled = String(err).toLowerCase().includes("отмен");
            if (resolvedType === "modpack") finishMrpackInstallUi(err);
            vBtn.disabled = false;
            vBtn.textContent = cancelled ? "Установить" : "Ошибка";
            if (!cancelled) showToast(err, "error");
          }
        };

        vRow.appendChild(vLeft);
        vRow.appendChild(vBtn);
        verList.appendChild(vRow);
      }
      bodyArea.appendChild(verList);
    }
  }

  pane.appendChild(bodyArea);
}

async function selectModrinthProject(hit, forcedSource = null) {
  selectedModHit = hit;
  selectedModDetails = null;
  selectedModVersions = [];
  manualDownloadInfo = null;
  selectedModActiveSource = forcedSource || hit.sources?.[0] || {
    provider: hit.primary_provider || "modrinth",
    project_id: hit.primary_id || hit.project_id,
    slug: hit.slug,
    url: "",
  };

  document.querySelectorAll(".mod-list-item").forEach((el) => {
    el.classList.toggle("active", el.dataset.projectId === (hit.canonical_key || hit.primary_id));
  });

  renderModDetailPane();

  const projectType = document.getElementById("modrinth-type").value;
  const activeProf = appState.profiles.find((p) => p.id === appState.active_profile_id);
  const compatMode = document.getElementById("modrinth-compat")?.value || "profile";
  const skipCompatFilter = projectType === "modpack" || compatMode === "any" || !activeProf;
  const filterMcVersion = skipCompatFilter ? "" : activeProf.mc_version;
  const filterLoader = skipCompatFilter ? "vanilla" : activeProf.loader;
  const prov = selectedModActiveSource.provider;
  const pid = selectedModActiveSource.project_id;

  try {
    const [details, versions] = await Promise.all([
      invoke("get_provider_project_cmd", { provider: prov, projectId: pid }),
      invoke("get_provider_versions_cmd", {
        provider: prov,
        projectId: pid,
        projectType,
        mcVersion: filterMcVersion,
        loader: filterLoader,
      }),
    ]);
    if (selectedModHit && selectedModActiveSource?.project_id === pid) {
      selectedModDetails = details;
      selectedModVersions = versions;
      renderModDetailPane();
    }
  } catch (err) {
    if (selectedModHit && selectedModActiveSource?.project_id === pid) {
      const pane = document.getElementById("modrinth-detail-pane");
      pane.innerHTML = "";
      pane.appendChild(createErrorStateCard("Ошибка загрузки страницы: " + err, () => selectModrinthProject(hit, forcedSource)));
    }
  }
}

const MODRINTH_CATEGORIES_BY_TYPE = {
  mod: [
    ["all", "Все категории"],
    ["optimization", "Оптимизация"],
    ["technology", "Технологии"],
    ["magic", "Магия"],
    ["adventure", "Приключения"],
    ["decoration", "Декор"],
    ["utility", "Утилиты"],
    ["library", "Библиотеки"],
    ["worldgen", "Генерация мира"],
    ["equipment", "Снаряжение"],
    ["food", "Еда и фермерство"],
    ["mobs", "Мобы"],
    ["storage", "Хранилище"],
    ["cursed", "Необычные / Cursed"],
  ],
  modpack: [
    ["all", "Все категории"],
    ["optimization", "Оптимизация"],
    ["quests", "С квестами"],
    ["technology", "Индустриальные"],
    ["magic", "Магические"],
    ["adventure", "Приключения"],
    ["hardcore", "Хардкор"],
    ["lightweight", "Лёгкие сборки"],
    ["multiplayer", "Для серверов"],
  ],
  shader: [
    ["all", "Все категории"],
    ["realistic", "Реалистичные"],
    ["vanilla-like", "Ванильные"],
    ["fantasy", "Фэнтези"],
    ["cartoon", "Мультяшные"],
    ["cursed", "Необычные"],
  ],
  resourcepack: [
    ["all", "Все категории"],
    ["16x", "16x"],
    ["32x", "32x"],
    ["64x", "64x"],
    ["128x", "128x"],
    ["512x+", "512x+"],
    ["optimization", "Оптимизация"],
    ["combat", "PvP / Бой"],
    ["modded", "Для модов"],
    ["realistic", "Реалистичные"],
    ["simplistic", "Минимализм"],
  ],
};

let modSearchOffset = 0;
let modSearchHasMore = true;
let modSearchLoading = false;
let modSearchToken = 0;
let modScrollObserver = null;

function syncModrinthCategoryOptions() {
  const typeEl = document.getElementById("modrinth-type");
  const catEl = document.getElementById("modrinth-category");
  const envEl = document.getElementById("modrinth-env");
  if (!typeEl || !catEl) return;

  const pType = typeEl.value || "mod";
  const prev = catEl.value;
  const list = MODRINTH_CATEGORIES_BY_TYPE[pType] || [["all", "Все категории"]];
  catEl.innerHTML = "";
  for (const [val, label] of list) {
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = label;
    catEl.appendChild(opt);
  }
  if (list.some(([val]) => val === prev)) {
    catEl.value = prev;
  } else {
    catEl.value = "all";
  }

  if (envEl) {
    envEl.style.display = pType === "mod" || pType === "modpack" ? "" : "none";
    if (pType !== "mod" && pType !== "modpack") {
      envEl.value = "all";
    }
  }
}

function updateModrinthFilterResetBtn() {
  const resetBtn = document.getElementById("btn-reset-modrinth-filters");
  if (!resetBtn) return;
  const sortVal = document.getElementById("modrinth-sort")?.value || "relevance";
  const catVal = document.getElementById("modrinth-category")?.value || "all";
  const envVal = document.getElementById("modrinth-env")?.value || "all";
  const compatVal = document.getElementById("modrinth-compat")?.value || "profile";
  const dirty = sortVal !== "relevance" || catVal !== "all" || envVal !== "all" || compatVal !== "profile";
  resetBtn.style.display = dirty ? "inline-flex" : "none";
}

function createModrinthHitRow(hit, projectType) {
  const fallbackEmoji = projectType === "shader" ? "✨"
    : projectType === "resourcepack" ? "🎨"
    : projectType === "modpack" ? "📦" : "🧩";

  const rowKey = hit.canonical_key || hit.primary_id;
  const row = document.createElement("div");
  row.className = "mod-list-item stagger-enter";
  row.dataset.projectId = rowKey;
  if (selectedModHit && (selectedModHit.canonical_key || selectedModHit.primary_id) === rowKey) {
    row.classList.add("active");
  }

  if (hit.icon_url) {
    const img = document.createElement("img");
    img.className = "mod-icon";
    img.src = hit.icon_url;
    img.alt = hit.title;
    img.loading = "lazy";
    img.decoding = "async";
    img.onerror = () => {
      const fb = document.createElement("div");
      fb.className = "mod-icon-fallback";
      fb.textContent = fallbackEmoji;
      img.replaceWith(fb);
    };
    row.appendChild(img);
  } else {
    const fb = document.createElement("div");
    fb.className = "mod-icon-fallback";
    fb.textContent = fallbackEmoji;
    row.appendChild(fb);
  }

  const meta = document.createElement("div");
  meta.className = "mod-meta";
  meta.style.flex = "1";

  const titleRow = document.createElement("div");
  titleRow.style.cssText = "display:flex; justify-content:space-between; align-items:center; gap:6px;";

  const titleEl = document.createElement("div");
  titleEl.className = "mod-title";
  titleEl.textContent = hit.title;

  const dlEl = document.createElement("span");
  dlEl.style.cssText = "font-size:11px; color:var(--text-muted); flex-shrink:0;";
  dlEl.textContent = "⬇ " + formatDownloads(hit.downloads);

  titleRow.appendChild(titleEl);
  const srcs = hit.sources || [];
  if (srcs.some((s) => s.provider === "modrinth")) {
    const mrB = document.createElement("span");
    mrB.className = "provider-badge-mr";
    mrB.textContent = "MR";
    titleRow.appendChild(mrB);
  }
  if (srcs.some((s) => s.provider === "curseforge")) {
    const cfB = document.createElement("span");
    cfB.className = "provider-badge-cf";
    cfB.textContent = "CF";
    titleRow.appendChild(cfB);
  }
  if (srcs.some((s) => installedProjectIds.has(s.project_id))) {
    const instBadge = document.createElement("span");
    instBadge.className = "installed-badge";
    instBadge.textContent = "✓ Установлено";
    titleRow.appendChild(instBadge);
  }
  titleRow.appendChild(dlEl);

  const subEl = document.createElement("div");
  subEl.className = "mod-sub";
  subEl.textContent = "by " + hit.author;

  const descEl = document.createElement("div");
  descEl.className = "mod-list-desc";
  descEl.textContent = hit.description;

  meta.appendChild(titleRow);
  meta.appendChild(subEl);
  meta.appendChild(descEl);
  row.appendChild(meta);

  row.onclick = () => selectModrinthProject(hit);
  return row;
}

function attachModrinthScrollSentinel(container) {
  let sentinel = document.getElementById("modrinth-scroll-sentinel");
  if (sentinel) sentinel.remove();

  sentinel = document.createElement("div");
  sentinel.id = "modrinth-scroll-sentinel";
  sentinel.className = "mod-scroll-sentinel";
  sentinel.textContent = modSearchHasMore
    ? (modSearchLoading ? "Загрузка следующих..." : "Прокрутите вниз для подгрузки...")
    : (currentModHits.length ? "Показаны все найденные результаты" : "");
  container.appendChild(sentinel);

  if (modScrollObserver) {
    modScrollObserver.disconnect();
  }
  if (modSearchHasMore && "IntersectionObserver" in window) {
    modScrollObserver = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting) && modSearchHasMore && !modSearchLoading) {
          runModrinthSearch(true);
        }
      },
      { root: container, rootMargin: "220px" }
    );
    modScrollObserver.observe(sentinel);
  }
}

async function runModrinthSearch(append = false) {
  if (!appState) return;
  if (append && (modSearchLoading || !modSearchHasMore)) return;

  const query = document.getElementById("modrinth-query").value;
  const projectType = document.getElementById("modrinth-type").value;
  const sortIndex = document.getElementById("modrinth-sort")?.value || "relevance";
  const category = document.getElementById("modrinth-category")?.value || "all";
  const environment = document.getElementById("modrinth-env")?.value || "all";
  const compatMode = document.getElementById("modrinth-compat")?.value || "profile";
  updateModrinthFilterResetBtn();

  const activeProf = appState.profiles.find((p) => p.id === appState.active_profile_id);
  const mcVersion = compatMode === "any" || !activeProf ? "" : activeProf.mc_version;
  const loader = compatMode === "any" || !activeProf ? "vanilla" : activeProf.loader;

  const container = document.getElementById("modrinth-results");
  const token = append ? modSearchToken : ++modSearchToken;

  if (!append) {
    modSearchOffset = 0;
    modSearchHasMore = true;
    currentModHits = [];
    container.scrollTop = 0;
    renderSkeletonList(container, 5);
  }

  modSearchLoading = true;
  const existingSentinel = document.getElementById("modrinth-scroll-sentinel");
  if (append && existingSentinel) {
    existingSentinel.textContent = "Загрузка следующих...";
  }

  try {
    const providerFilter = document.getElementById("modrinth-provider")?.value || "all";
    const hits = await invoke("search_unified_cmd", {
      query,
      projectType,
      mcVersion,
      loader,
      providerFilter,
      offset: modSearchOffset,
      index: sortIndex,
      category,
      environment,
    });

    if (token !== modSearchToken) return;
    modSearchLoading = false;

    if (!append) {
      container.innerHTML = "";
    } else {
      const oldSentinel = document.getElementById("modrinth-scroll-sentinel");
      if (oldSentinel) oldSentinel.remove();
    }

    const batch = Array.isArray(hits) ? hits : [];
    const knownIds = new Set(currentModHits.map((h) => h.canonical_key || h.primary_id));
    const freshHits = batch.filter((h) => !knownIds.has(h.canonical_key || h.primary_id));

    currentModHits = currentModHits.concat(freshHits);
    modSearchOffset += batch.length;
    if (batch.length < 24) {
      modSearchHasMore = false;
    }

    if (!currentModHits.length) {
      container.innerHTML = "";
      container.appendChild(createEmptyStateCard("Ничего не найдено по заданным фильтрам.", "Сбросить фильтры", () => {
        document.getElementById("modrinth-query").value = "";
        document.getElementById("btn-reset-modrinth-filters")?.click();
      }));
      selectedModHit = null;
      renderModDetailPane();
      return;
    }

    freshHits.forEach((hit, idx) => {
      const rowEl = createModrinthHitRow(hit, projectType);
      rowEl.style.setProperty("--stagger-i", String(Math.min(idx, 8)));
      container.appendChild(rowEl);
    });

    attachModrinthScrollSentinel(container);

    if (!append) {
      selectModrinthProject(currentModHits[0]);
    }
  } catch (err) {
    if (token !== modSearchToken) return;
    modSearchLoading = false;
    if (!append) {
      container.innerHTML = "";
      container.appendChild(createErrorStateCard("Ошибка поиска: " + err, () => runModrinthSearch(false)));
    } else {
      attachModrinthScrollSentinel(container);
    }
  }
}

syncModrinthCategoryOptions();

document.getElementById("btn-search-modrinth").onclick = () => runModrinthSearch(false);
document.getElementById("modrinth-type").onchange = () => {
  syncModrinthCategoryOptions();
  runModrinthSearch(false);
};
document.getElementById("modrinth-sort").onchange = () => runModrinthSearch(false);
document.getElementById("modrinth-category").onchange = () => runModrinthSearch(false);
document.getElementById("modrinth-env").onchange = () => runModrinthSearch(false);
document.getElementById("modrinth-compat").onchange = () => runModrinthSearch(false);
document.getElementById("modrinth-provider").onchange = () => runModrinthSearch(false);

document.querySelectorAll(".catalog-provider-tab").forEach((tab) => {
  tab.onclick = () => {
    const prov = tab.dataset.providerTab || "all";
    const sel = document.getElementById("modrinth-provider");
    if (sel) sel.value = prov;
    document.querySelectorAll(".catalog-provider-tab").forEach((t) => t.classList.toggle("active", t === tab));
    runModrinthSearch(false);
  };
});

listen("downloads-jar-detected", (event) => {
  const p = event?.payload;
  const bar = document.getElementById("downloads-detected-bar");
  if (!p || !bar) return;
  showToast(`В Downloads найден ${p.filename} — можно перенести в mods/`, "info", 5500);
  bar.style.display = "flex";
  bar.innerHTML = `
    <span>В папке Downloads найден <code>${escapeHtml(p.filename)}</code></span>
    <div style="display:flex; gap:8px;">
      <button class="btn-primary" id="btn-move-dl-mod" style="padding:5px 12px; font-size:11px;">Перенести в mods/</button>
      <button class="btn-soft" id="btn-dismiss-dl-mod" style="padding:5px 10px; font-size:11px;">Скрыть</button>
    </div>
  `;
  bar.querySelector("#btn-dismiss-dl-mod").onclick = () => { bar.style.display = "none"; };
  bar.querySelector("#btn-move-dl-mod").onclick = async () => {
    try {
      const fname = await invoke("move_downloaded_mod_cmd", {
        profileId: p.profile_id,
        sourcePath: p.full_path,
      });
      bar.style.display = "none";
      manualDownloadInfo = null;
      renderModDetailPane();
      const targetProf = appState?.profiles?.find((pr) => pr.id === p.profile_id);
      if (targetProf && targetProf.id === appState?.active_profile_id) {
        refreshProfileTelemetry(targetProf);
      }
      showToast(`Мод перенесён в mods/: ${fname}`, "success");
    } catch (err) {
      showToast("Ошибка переноса: " + err, "error");
    }
  };
});

async function refreshCurseForgeKeyStatus() {
  const badge = document.getElementById("cf-key-status");
  const dot = document.getElementById("cf-tab-status-dot");
  try {
    const ok = await invoke("get_curseforge_key_status_cmd");
    if (badge) {
      badge.textContent = ok ? "Подключён" : "Не настроен";
      badge.style.color = ok ? "#4ade80" : "";
    }
    if (dot) {
      dot.classList.toggle("active", Boolean(ok));
      dot.title = ok ? "CurseForge API подключён" : "API-ключ не задан";
    }
  } catch (e) {}
}

document.getElementById("btn-save-cf-key").onclick = async () => {
  const inp = document.getElementById("cf-api-key-input");
  const val = inp?.value || "";
  try {
    const ok = await invoke("set_curseforge_api_key_cmd", { apiKey: val });
    if (inp) inp.value = "";
    await refreshCurseForgeKeyStatus();
    showToast(ok ? "API-ключ CurseForge сохранён" : "Ключ CurseForge очищен", "success");
  } catch (err) {
    showToast("Ошибка сохранения ключа: " + err, "error");
  }
};
refreshCurseForgeKeyStatus();
document.getElementById("btn-reset-modrinth-filters").onclick = () => {
  document.getElementById("modrinth-sort").value = "relevance";
  document.getElementById("modrinth-category").value = "all";
  document.getElementById("modrinth-env").value = "all";
  document.getElementById("modrinth-compat").value = "profile";
  runModrinthSearch(false);
};
let modSearchDebounceTimer = null;
const modQueryEl = document.getElementById("modrinth-query");
if (modQueryEl) {
  modQueryEl.addEventListener("input", () => {
    clearTimeout(modSearchDebounceTimer);
    modSearchDebounceTimer = setTimeout(() => {
      if (document.getElementById("tab-mods")?.classList.contains("active")) {
        runModrinthSearch(false);
      }
    }, 300);
  });
  modQueryEl.onkeydown = (e) => {
    if (e.key === "Enter") {
      clearTimeout(modSearchDebounceTimer);
      runModrinthSearch(false);
    }
  };
}
document.getElementById("modrinth-results").addEventListener("scroll", (e) => {
  const el = e.currentTarget;
  if (modSearchHasMore && !modSearchLoading && el.scrollTop + el.clientHeight >= el.scrollHeight - 220) {
    runModrinthSearch(true);
  }
});

const ramSlider = document.getElementById("ram-slider");
ramSlider.oninput = () => {
  const mb = parseInt(ramSlider.value, 10) || 4096;
  document.getElementById("ram-label").textContent = `${mb} МБ (${(mb / 1024).toFixed(1)} ГБ)`;
};

document.querySelectorAll("[data-res-preset]").forEach((btn) => {
  btn.onclick = () => {
    const preset = btn.dataset.resPreset;
    const wEl = document.getElementById("win-width");
    const hEl = document.getElementById("win-height");
    const fsEl = document.getElementById("chk-fullscreen");
    if (preset === "1280x720") {
      if (wEl) wEl.value = 1280;
      if (hEl) hEl.value = 720;
      if (fsEl) fsEl.checked = false;
    } else if (preset === "1920x1080") {
      if (wEl) wEl.value = 1920;
      if (hEl) hEl.value = 1080;
      if (fsEl) fsEl.checked = false;
    } else if (preset === "fullscreen") {
      if (fsEl) fsEl.checked = true;
    }
  };
});

async function refreshStorageInfo() {
  const pathEl = document.getElementById("storage-instances-path");
  const sumEl = document.getElementById("storage-size-summary");
  if (!pathEl && !sumEl) return;
  try {
    const info = await invoke("get_storage_info_cmd");
    if (pathEl) {
      pathEl.textContent = info.instances_path || "—";
      pathEl.title = info.instances_path || "";
    }
    if (sumEl) {
      sumEl.textContent = `Сборок: ${info.instances_count} • Всего: ${info.total_size_mb} МБ • Кэш: ${info.cache_size_mb} МБ`;
    }
  } catch (e) {}
}

document.getElementById("btn-open-instances-root")?.addEventListener("click", () => {
  invoke("open_instances_root_cmd").catch((err) => showToast("Ошибка: " + err, "error"));
});

document.getElementById("btn-clear-cache")?.addEventListener("click", async () => {
  const btn = document.getElementById("btn-clear-cache");
  if (btn) btn.disabled = true;
  try {
    const freed = await invoke("clear_launcher_cache_cmd");
    await refreshStorageInfo();
    showToast(`Кэш очищен (освобождено ${freed} МБ)`, "success");
  } catch (err) {
    showToast("Ошибка очистки кэша: " + err, "error");
  } finally {
    if (btn) btn.disabled = false;
  }
});

document.getElementById("btn-settings-verify-integrity")?.addEventListener("click", async () => {
  const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
  if (!activeProf) {
    showToast("Нет активной сборки", "warn");
    return;
  }
  const btn = document.getElementById("btn-settings-verify-integrity");
  if (btn) { btn.disabled = true; btn.textContent = "Проверка..."; }
  try {
    const rep = await invoke("verify_and_repair_profile_cmd", { profileId: activeProf.id });
    if (rep.ok && rep.repaired_files === 0) {
      showToast(`Целостность «${activeProf.name}» OK (${rep.checked_files} файлов)`, "success");
    } else if (rep.ok) {
      showToast(`Восстановлено файлов: ${rep.repaired_files} из ${rep.checked_files}`, "success");
    } else {
      showToast(`Найдены битые моды (${rep.corrupted_mods.length}): ${rep.corrupted_mods.join(", ")}`, "error", 6500);
    }
  } catch (err) {
    showToast("Ошибка проверки целостности: " + err, "error");
  } finally {
    if (btn) { btn.disabled = false; btn.textContent = "Проверить целостность активной сборки"; }
  }
});

document.getElementById("btn-save-settings").onclick = async () => {
  const settings = {
    ram_mb: parseInt(ramSlider.value, 10),
    width: parseInt(document.getElementById("win-width").value, 10) || 1280,
    height: parseInt(document.getElementById("win-height").value, 10) || 720,
    close_on_launch: Boolean(document.getElementById("chk-close-on-launch")?.checked),
    fullscreen: Boolean(document.getElementById("chk-fullscreen")?.checked),
  };
  appState = await invoke("update_settings", { settings });
  const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
  if (activeProf) refreshProfileTelemetry(activeProf);
  showToast("Настройки сохранены", "success");
};

// --- Галерея Lightbox, Crash Doctor, Горячие клавиши и Drag-and-Drop ---
function openGalleryLightbox(url, caption) {
  const modal = document.getElementById("gallery-lightbox-modal");
  const img = document.getElementById("lightbox-img");
  const cap = document.getElementById("lightbox-caption");
  if (!modal || !img) return;
  img.src = url;
  if (cap) {
    cap.textContent = caption || "";
    cap.style.display = caption ? "block" : "none";
  }
  modal.classList.add("open");
}

document.getElementById("close-lightbox-modal").onclick = () => {
  document.getElementById("gallery-lightbox-modal").classList.remove("open");
};

document.getElementById("close-crash-modal").onclick = () => {
  document.getElementById("crash-doctor-modal").classList.remove("open");
};

document.getElementById("crash-open-console").onclick = () => {
  document.getElementById("crash-doctor-modal").classList.remove("open");
  switchTab("console");
};

function openCrashDoctor(payload) {
  const diag = payload?.diagnosis;
  if (!diag) return;
  const modal = document.getElementById("crash-doctor-modal");
  document.getElementById("crash-summary").textContent = diag.summary;

  const metaRow = document.getElementById("crash-meta-row");
  if (metaRow) {
    const chips = [];
    if (diag.is_silent_crash) chips.push('<span class="titlebar-badge">Тихое падение (без crash-report)</span>');
    if (typeof diag.free_disk_mb === "number") chips.push(`<span class="titlebar-badge">Свободно на диске: ${diag.free_disk_mb} МБ</span>`);
    if (payload.exit_code !== null && payload.exit_code !== undefined) chips.push(`<span class="titlebar-badge">Код: ${payload.exit_code}</span>`);
    metaRow.innerHTML = chips.join("");
    metaRow.style.display = chips.length ? "flex" : "none";
  }

  document.getElementById("crash-advice").textContent = diag.advice;
  document.getElementById("crash-excerpt").textContent = diag.log_excerpt || "Лог пуст.";

  document.getElementById("crash-copy-report").onclick = async () => {
    try {
      await navigator.clipboard.writeText(diag.compact_report || `${diag.summary}\n${diag.advice}\n\n${diag.log_excerpt}`);
      showToast("Диагностический отчёт скопирован в буфер обмена", "success");
    } catch (e) {}
  };

  const suspectsEl = document.getElementById("crash-suspects");
  suspectsEl.innerHTML = "";
  if (diag.suspects && diag.suspects.length > 0) {
    suspectsEl.style.display = "flex";
    for (const s of diag.suspects) {
      const chip = document.createElement("span");
      chip.className = "crash-suspect-chip";
      chip.textContent = s;
      suspectsEl.appendChild(chip);
    }
  } else {
    suspectsEl.style.display = "none";
  }

  const fixBtn = document.getElementById("crash-fix-action");
  if (diag.cause_code === "oom") {
    fixBtn.style.display = "inline-flex";
    fixBtn.textContent = "Увеличить ОЗУ";
    fixBtn.onclick = () => {
      modal.classList.remove("open");
      switchTab("settings");
    };
  } else if (diag.cause_code === "missing_dependency" || diag.cause_code === "incompatible_mods" || diag.cause_code === "mixin_error") {
    fixBtn.style.display = "inline-flex";
    fixBtn.textContent = "Открыть моды сборки";
    fixBtn.onclick = () => {
      modal.classList.remove("open");
      if (payload.profile_id) openProfileInspector(payload.profile_id);
    };
  } else {
    fixBtn.style.display = "none";
  }

  document.getElementById("crash-upload-mclogs").onclick = async () => {
    const btn = document.getElementById("crash-upload-mclogs");
    btn.disabled = true;
    btn.textContent = "Загрузка...";
    try {
      const raw = allConsoleLines.map((l) => l.text).join("\n") || diag.log_excerpt;
      const url = await invoke("upload_crash_log", { rawLog: raw });
      try { await navigator.clipboard.writeText(url); } catch (e) {}
      showToast(`Лог загружен и ссылка скопирована: ${url}`, "success", 6000);
    } catch (err) {
      showToast("Ошибка загрузки на mclo.gs: " + err, "error");
    } finally {
      btn.disabled = false;
      btn.textContent = "Загрузить на mclo.gs";
    }
  };

  modal.classList.add("open");
}

// Закрытие модалок по Escape и клику по фону + Ctrl+F
document.querySelectorAll(".modal-backdrop").forEach((backdrop) => {
  backdrop.addEventListener("click", (e) => {
    if (e.target !== backdrop) return;
    if (backdrop.id === "account-modal") {
      document.getElementById("close-acc-modal")?.click();
    } else if (backdrop.id === "confirm-action-modal") {
      document.getElementById("confirm-action-cancel")?.click();
    } else {
      backdrop.classList.remove("open");
    }
  });
});

window.addEventListener("keydown", (e) => {
  const tag = (document.activeElement?.tagName || "").toUpperCase();
  const inEditable = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || document.activeElement?.isContentEditable;

  if (e.key === "Escape") {
    const openModals = Array.from(document.querySelectorAll(".modal-backdrop.open"));
    if (openModals.length > 0) {
      const top = openModals[openModals.length - 1];
      if (top.id === "account-modal") {
        document.getElementById("close-acc-modal")?.click();
      } else if (top.id === "confirm-action-modal") {
        document.getElementById("confirm-action-cancel")?.click();
      } else {
        top.classList.remove("open");
      }
    }
  } else if (e.key === "Enter" && !inEditable && tag !== "BUTTON") {
    const openModals = Array.from(document.querySelectorAll(".modal-backdrop.open"));
    if (openModals.length > 0) {
      const top = openModals[openModals.length - 1];
      if (top.id === "confirm-action-modal") {
        e.preventDefault();
        document.getElementById("confirm-action-ok")?.click();
      } else if (top.id === "confirm-delete-modal") {
        e.preventDefault();
        document.getElementById("confirm-del-prof")?.click();
      } else if (top.id === "mrpack-options-modal") {
        e.preventDefault();
        document.getElementById("submit-mrpack-import")?.click();
      }
    }
  } else if (((e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === "f" || e.key.toLowerCase() === "k")) || (e.key === "/" && !inEditable && !e.ctrlKey && !e.metaKey && !e.altKey)) {
    if (inspModal.classList.contains("open")) {
      const inp = document.getElementById("inspector-search-input");
      if (inp) { e.preventDefault(); inp.focus(); }
    } else if (document.getElementById("tab-console")?.classList.contains("active")) {
      const cs = document.getElementById("console-search");
      if (cs) { e.preventDefault(); cs.focus(); }
    } else {
      if (!document.getElementById("tab-mods")?.classList.contains("active")) {
        switchTab("mods");
      }
      const q = document.getElementById("modrinth-query");
      if (q) { e.preventDefault(); q.focus(); }
    }
  }
});

// Нативный Tauri Drag-and-Drop
if (typeof appWindow?.onDragDropEvent === "function") {
  const dropOverlay = document.getElementById("dropzone-overlay");
  appWindow.onDragDropEvent(async (event) => {
    const p = event?.payload;
    if (!p) return;
    if (p.type === "enter" || p.type === "over") {
      dropOverlay?.classList.add("active");
    } else if (p.type === "leave") {
      dropOverlay?.classList.remove("active");
    } else if (p.type === "drop") {
      dropOverlay?.classList.remove("active");
      const paths = p.paths || [];
      if (!paths.length) return;
      const activeProfId = inspectedDetails?.profile?.id || appState?.active_profile_id;
      for (const filePath of paths) {
        const lower = String(filePath).toLowerCase();
        if (lower.endsWith(".mrpack")) {
          await runMrpackImport(filePath, null);
        } else if (lower.endsWith(".zip")) {
          if (inspModal.classList.contains("open") && (inspectorCategory === "shader" || inspectorCategory === "resourcepack") && activeProfId) {
            try {
              const res = await invoke("install_local_file_cmd", { profileId: activeProfId, path: filePath, category: inspectorCategory });
              showToast(`Добавлено в сборку: ${res}`, "success");
              await openProfileInspector(activeProfId);
            } catch (err) {
              showToast("Ошибка добавления файла: " + err, "error");
            }
          } else {
            await runMrpackImport(filePath, null);
          }
        } else if (lower.endsWith(".jar")) {
          if (!activeProfId) {
            showToast("Выберите активную сборку для добавления мода", "warn");
            continue;
          }
          try {
            const res = await invoke("install_local_file_cmd", { profileId: activeProfId, path: filePath, category: "mod" });
            showToast(`Мод добавлен: ${res.replace("mod:", "")}`, "success");
            if (inspModal.classList.contains("open")) {
              await openProfileInspector(activeProfId);
            }
          } catch (err) {
            showToast("Ошибка добавления мода: " + err, "error");
          }
        } else {
          showToast("Неподдерживаемый формат файла", "warn");
        }
      }
    }
  });
}

// --- Запуск игры, умная консоль и события от Rust ---
const consoleBox = document.getElementById("console-output");
const CONSOLE_MAX_DOM_LINES = 1800;
const CONSOLE_MAX_MEMORY_LINES = 25000;
let allConsoleLines = [];
let viewedConsoleLines = null;
let consoleSource = "live";
let consoleFilterText = "";
let consoleFilterLevel = "all";
let consoleAutoScroll = true;
let consoleDomPending = [];
let consoleRafId = null;

consoleBox.addEventListener("scroll", () => {
  const atBottom = consoleBox.scrollHeight - consoleBox.scrollTop - consoleBox.clientHeight < 36;
  consoleAutoScroll = atBottom;
});

function classifyLogLevel(msg) {
  const up = msg.toUpperCase();
  if (up.includes("[STDERR]") || up.includes("/ERROR]") || up.includes("[ОШИБКА]") || up.includes("EXCEPTION") || up.includes("FATAL")) {
    return "error";
  }
  if (up.includes("/WARN]") || up.includes("WARNING")) {
    return "warn";
  }
  if (msg.startsWith("[Void Launcher]")) {
    return "launcher";
  }
  return "info";
}

function makeConsoleEntry(msg) {
  const text = String(msg);
  return { text, lower: text.toLowerCase(), level: classifyLogLevel(text) };
}

function getActiveConsoleLines() {
  return consoleSource === "live" ? allConsoleLines : (viewedConsoleLines || []);
}

function isLiveConsoleVisible() {
  return (
    consoleSource === "live" &&
    Boolean(document.getElementById("tab-console")?.classList.contains("active"))
  );
}

function lineMatchesConsoleFilter(entry) {
  if (consoleFilterLevel === "error" && entry.level !== "error") return false;
  if (consoleFilterLevel === "warn" && entry.level !== "warn" && entry.level !== "error") return false;
  if (consoleFilterText && !entry.lower.includes(consoleFilterText)) return false;
  return true;
}

function createConsoleLineEl(entry) {
  const div = document.createElement("div");
  div.className = "log-line" +
    (entry.level === "error" ? " log-err" : entry.level === "warn" ? " log-warn" : entry.level === "launcher" ? " log-launcher" : "");
  div.textContent = entry.text;
  return div;
}

function trimConsoleDomNodes() {
  let excess = consoleBox.childNodes.length - CONSOLE_MAX_DOM_LINES;
  while (excess > 0 && consoleBox.firstChild) {
    consoleBox.removeChild(consoleBox.firstChild);
    excess--;
  }
}

function rerenderConsole() {
  if (consoleRafId !== null) {
    cancelAnimationFrame(consoleRafId);
    consoleRafId = null;
  }
  consoleDomPending = [];
  consoleBox.innerHTML = "";
  const sourceLines = getActiveConsoleLines();
  const matched = [];
  for (let i = 0; i < sourceLines.length; i++) {
    const entry = sourceLines[i];
    if (lineMatchesConsoleFilter(entry)) {
      matched.push(entry);
    }
  }
  const frag = document.createDocumentFragment();
  let startIdx = 0;
  if (matched.length > CONSOLE_MAX_DOM_LINES) {
    startIdx = matched.length - CONSOLE_MAX_DOM_LINES;
    frag.appendChild(
      createConsoleLineEl({
        text: `[Void Launcher] Показаны последние ${CONSOLE_MAX_DOM_LINES} из ${matched.length} строк (полный лог доступен для поиска, копирования и mclo.gs)`,
        level: "launcher",
      })
    );
  }
  for (let i = startIdx; i < matched.length; i++) {
    frag.appendChild(createConsoleLineEl(matched[i]));
  }
  consoleBox.appendChild(frag);
  if (consoleAutoScroll) {
    consoleBox.scrollTop = consoleBox.scrollHeight;
  }
}

document.querySelectorAll("[data-console-source]").forEach((btn) => {
  btn.onclick = async () => {
    const nextSource = btn.dataset.consoleSource || "live";
    consoleSource = nextSource;
    document.querySelectorAll("[data-console-source]").forEach((b) => b.classList.toggle("active-toggle-btn", b === btn));
    if (nextSource === "live") {
      viewedConsoleLines = null;
      rerenderConsole();
      return;
    }
    const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
    if (!activeProf) {
      viewedConsoleLines = [makeConsoleEntry("[Void Launcher] Выберите активную сборку.")];
      rerenderConsole();
      return;
    }
    consoleBox.innerHTML = `<div class="log-line log-launcher">Загрузка ${nextSource === "latest" ? "latest.log" : "crash-report"}...</div>`;
    try {
      const res = await invoke("read_profile_log_cmd", { profileId: activeProf.id, source: nextSource });
      const lines = String(res?.content || "").split(/\r?\n/);
      viewedConsoleLines = lines.map(makeConsoleEntry);
      rerenderConsole();
    } catch (err) {
      viewedConsoleLines = [makeConsoleEntry(`[Ошибка] ${err}`)];
      rerenderConsole();
    }
  };
});

document.getElementById("btn-console-crash-doctor")?.addEventListener("click", async () => {
  const activeProf = appState?.profiles?.find((p) => p.id === appState.active_profile_id);
  if (!activeProf) {
    showToast("Нет активной сборки для анализа", "warn");
    return;
  }
  const btn = document.getElementById("btn-console-crash-doctor");
  if (btn) btn.disabled = true;
  try {
    const diagnosis = await invoke("run_crash_doctor_cmd", { profileId: activeProf.id });
    openCrashDoctor({ profile_id: activeProf.id, exit_code: null, crashed: true, diagnosis });
  } catch (err) {
    showToast("Ошибка Crash Doctor: " + err, "error");
  } finally {
    if (btn) btn.disabled = false;
  }
});

document.getElementById("btn-clear-console").onclick = () => {
  if (consoleRafId !== null) {
    cancelAnimationFrame(consoleRafId);
    consoleRafId = null;
  }
  consoleDomPending = [];
  if (consoleSource === "live") {
    allConsoleLines = [];
  } else {
    viewedConsoleLines = [];
  }
  consoleBox.innerHTML = "";
};

document.getElementById("console-search").oninput = (e) => {
  consoleFilterText = e.target.value.trim().toLowerCase();
  rerenderConsole();
};

document.querySelectorAll("[data-log-level]").forEach((btn) => {
  btn.onclick = () => {
    consoleFilterLevel = btn.dataset.logLevel || "all";
    document.querySelectorAll("[data-log-level]").forEach((b) => b.classList.remove("active-toggle-btn"));
    btn.classList.add("active-toggle-btn");
    rerenderConsole();
  };
});

document.getElementById("btn-copy-console").onclick = async () => {
  try {
    await navigator.clipboard.writeText(getActiveConsoleLines().map((l) => l.text).join("\n"));
    showToast("Лог консоли скопирован в буфер обмена", "success");
  } catch (e) {}
};

document.getElementById("btn-upload-mclogs").onclick = async () => {
  const btn = document.getElementById("btn-upload-mclogs");
  btn.disabled = true;
  btn.textContent = "Загрузка...";
  try {
    const raw = getActiveConsoleLines().map((l) => l.text).join("\n");
    const url = await invoke("upload_crash_log", { rawLog: raw });
    try { await navigator.clipboard.writeText(url); } catch (e) {}
    showToast(`Лог загружен и ссылка скопирована: ${url}`, "success", 6000);
  } catch (err) {
    showToast("Ошибка загрузки на mclo.gs: " + err, "error");
  } finally {
    btn.disabled = false;
    btn.textContent = "Загрузить на mclo.gs";
  }
};

let launchCancelRequested = false;

function setPlayButtonsState(disabled, label, iconName = "play") {
  const playBtn = document.getElementById("btn-play");
  const mistyPlayBtn = document.getElementById("misty-play-btn");
  const spotlightPlayBtn = document.getElementById("spotlight-play-btn");
  if (playBtn) {
    playBtn.disabled = disabled;
    setBtnIco(playBtn, iconName, label);
  }
  if (mistyPlayBtn) {
    mistyPlayBtn.disabled = disabled;
    setBtnIco(mistyPlayBtn, iconName, label);
  }
  if (spotlightPlayBtn) {
    spotlightPlayBtn.disabled = disabled;
    setBtnIco(spotlightPlayBtn, iconName, label);
  }
}

function setStopButtonsState(visible, label = "ОТМЕНА", disabled = false, iconName = "close") {
  const stopBtn = document.getElementById("btn-stop");
  const mistyStopBtn = document.getElementById("misty-stop-btn");
  if (stopBtn) {
    stopBtn.style.display = visible ? "inline-flex" : "none";
    setBtnIco(stopBtn, iconName, label);
    stopBtn.disabled = disabled;
  }
  if (mistyStopBtn) {
    mistyStopBtn.style.display = visible ? "inline-flex" : "none";
    setBtnIco(mistyStopBtn, iconName, label);
    mistyStopBtn.disabled = disabled;
  }
}

function flushConsoleDom() {
  consoleRafId = null;
  if (!consoleDomPending.length) return;
  const batch = consoleDomPending;
  consoleDomPending = [];
  if (!isLiveConsoleVisible()) return;

  const matching = [];
  for (let i = 0; i < batch.length; i++) {
    if (lineMatchesConsoleFilter(batch[i])) {
      matching.push(batch[i]);
    }
  }
  if (!matching.length) return;

  let startIdx = 0;
  if (matching.length >= CONSOLE_MAX_DOM_LINES) {
    startIdx = matching.length - CONSOLE_MAX_DOM_LINES;
    consoleBox.innerHTML = "";
  }
  const frag = document.createDocumentFragment();
  for (let i = startIdx; i < matching.length; i++) {
    frag.appendChild(createConsoleLineEl(matching[i]));
  }
  consoleBox.appendChild(frag);
  trimConsoleDomNodes();
  if (consoleAutoScroll) {
    consoleBox.scrollTop = consoleBox.scrollHeight;
  }
}

function enqueueLogLines(lines) {
  if (!lines || !lines.length) return;
  const visible = isLiveConsoleVisible();
  for (let i = 0; i < lines.length; i++) {
    const entry = makeConsoleEntry(lines[i]);
    allConsoleLines.push(entry);
    if (visible) {
      consoleDomPending.push(entry);
    }
  }
  if (allConsoleLines.length > CONSOLE_MAX_MEMORY_LINES + 2000) {
    allConsoleLines.splice(0, allConsoleLines.length - CONSOLE_MAX_MEMORY_LINES);
  }
  if (visible && consoleDomPending.length > 0 && consoleRafId === null) {
    consoleRafId = requestAnimationFrame(flushConsoleDom);
  }
}

listen("game-log", (event) => enqueueLogLines([event.payload]));
listen("game-log-batch", (event) => {
  if (Array.isArray(event.payload)) enqueueLogLines(event.payload);
});

listen("launch-progress", (event) => {
  if (launchCancelRequested) return;
  const { stage, percent, detail } = event.payload;
  document.getElementById("progress-stage").textContent = stage;
  document.getElementById("progress-detail").textContent = detail;
  document.getElementById("progress-fill").style.width = `${percent}%`;
});

listen("game-exited", (event) => {
  launchCancelRequested = false;
  gameRunning = false;
  document.body.classList.remove("game-running");
  ensureSakuraRunning();
  ensureSkinAnimRunning();
  setStopButtonsState(false);
  setPlayButtonsState(false, "ИГРАТЬ", "play");
  document.getElementById("progress-stage").textContent = "Готов к запуску";
  document.getElementById("progress-detail").textContent = "";
  document.getElementById("progress-fill").style.width = "0%";
  if (event?.payload?.crashed && event.payload.diagnosis) {
    openCrashDoctor(event.payload);
  }
});

document.getElementById("btn-play").onclick = async () => {
  if (gameRunning) return;
  launchCancelRequested = false;
  gameRunning = true;
  document.body.classList.add("game-running");
  stopSakuraLoop();
  stopSkinAnimLoop();
  setPlayButtonsState(true, "ЗАПУСК...", null);
  setStopButtonsState(true, "ОТМЕНА", false, "close");
  document.getElementById("progress-stage").textContent = "Подготовка запуска";
  document.getElementById("progress-detail").textContent = "Проверка файлов...";
  document.getElementById("progress-fill").style.width = "4%";
  await new Promise((r) => setTimeout(r, 16));
  try {
    await invoke("launch_game");
    if (launchCancelRequested) {
      await invoke("stop_game");
      gameRunning = false;
      document.body.classList.remove("game-running");
      ensureSakuraRunning();
      ensureSkinAnimRunning();
      setStopButtonsState(false);
      setPlayButtonsState(false, "ИГРАТЬ", "play");
      return;
    }
    setStopButtonsState(true, "СТОП", false, "stop");
    setPlayButtonsState(true, "В ИГРЕ", null);
    document.getElementById("progress-stage").textContent = "Игра запущена";
    document.getElementById("progress-detail").textContent = "Процесс активен";
    document.getElementById("progress-fill").style.width = "100%";
  } catch (err) {
    gameRunning = false;
    document.body.classList.remove("game-running");
    ensureSakuraRunning();
    ensureSkinAnimRunning();
    const msg = String(err || "");
    const wasCancelled = launchCancelRequested || msg.toLowerCase().includes("отмен");
    launchCancelRequested = false;
    setStopButtonsState(false);
    setPlayButtonsState(false, "ИГРАТЬ", "play");
    document.getElementById("progress-fill").style.width = "0%";
    document.getElementById("progress-detail").textContent = "";
    if (wasCancelled) {
      document.getElementById("progress-stage").textContent = "Запуск отменён";
      setTimeout(() => {
        if (document.getElementById("progress-stage").textContent === "Запуск отменён") {
          document.getElementById("progress-stage").textContent = "Готов к запуску";
        }
      }, 1800);
    } else {
      showToast("Ошибка запуска: " + msg, "error", 6000);
      document.getElementById("progress-stage").textContent = "Ошибка запуска";
    }
  }
};

async function handleCancelOrStopGame() {
  launchCancelRequested = true;
  setStopButtonsState(true, "ОТМЕНА...", true, "close");
  document.getElementById("progress-stage").textContent = "Отмена запуска...";
  document.getElementById("progress-detail").textContent = "";
  try {
    await invoke("stop_game");
  } catch (e) {
    console.error("Ошибка остановки:", e);
  } finally {
    gameRunning = false;
    document.body.classList.remove("game-running");
    ensureSakuraRunning();
    ensureSkinAnimRunning();
    setStopButtonsState(false);
    setPlayButtonsState(false, "ИГРАТЬ", "play");
    document.getElementById("progress-fill").style.width = "0%";
    document.getElementById("progress-stage").textContent = "Запуск отменён";
    setTimeout(() => {
      if (document.getElementById("progress-stage").textContent === "Запуск отменён") {
        document.getElementById("progress-stage").textContent = "Готов к запуску";
      }
    }, 1800);
  }
}

document.getElementById("btn-stop").onclick = handleCancelOrStopGame;
const mistyStopEl = document.getElementById("misty-stop-btn");
if (mistyStopEl) mistyStopEl.onclick = handleCancelOrStopGame;

(async () => {
  appState = await invoke("get_state");
  renderState();
})();

// --- Тема Misty Stage Custom: свой фон (JPG/PNG/WebP/GIF) + автоподбор палитры ---
(() => {
  const THEME_ID = "misty-stage-custom";
  const DB_NAME = "void_launcher_custom_themes";
  const STORE_NAME = "wallpapers";
  const STORE_KEY = "misty_stage_custom_bg";
  const PAL_LS_KEY = "vb_misty_custom_palette_v4";
  const META_LS_KEY = "vb_misty_custom_meta_v4";

  let currentBgUrl = null;
  let syncGen = 0;

  function openWallpaperDb() {
    return new Promise((resolve, reject) => {
      if (!window.indexedDB) return reject(new Error("IndexedDB недоступен"));
      const req = indexedDB.open(DB_NAME, 1);
      req.onupgradeneeded = () => {
        if (!req.result.objectStoreNames.contains(STORE_NAME)) {
          req.result.createObjectStore(STORE_NAME);
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
  }

  async function saveWallpaper(blob, fileName) {
    const db = await openWallpaperDb();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).put({ blob, fileName }, STORE_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }

  async function loadWallpaper() {
    const db = await openWallpaperDb();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readonly");
      const req = tx.objectStore(STORE_NAME).get(STORE_KEY);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => reject(req.error);
    });
  }

  async function deleteWallpaper() {
    const db = await openWallpaperDb();
    return new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).delete(STORE_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }

  function rgbToHsl(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    let h = 0, s = 0, l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
      else if (max === g) h = (b - r) / d + 2;
      else h = (r - g) / d + 4;
      h /= 6;
    }
    return [h * 360, s * 100, l * 100];
  }

  function hslToRgb(h, s, l) {
    h = ((h % 360) + 360) % 360;
    s = Math.max(0, Math.min(100, s)) / 100;
    l = Math.max(0, Math.min(100, l)) / 100;
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = l - c / 2;
    let r1 = 0, g1 = 0, b1 = 0;
    if (h < 60) { r1 = c; g1 = x; }
    else if (h < 120) { r1 = x; g1 = c; }
    else if (h < 180) { g1 = c; b1 = x; }
    else if (h < 240) { g1 = x; b1 = c; }
    else if (h < 300) { r1 = x; b1 = c; }
    else { r1 = c; b1 = x; }
    return [Math.round((r1 + m) * 255), Math.round((g1 + m) * 255), Math.round((b1 + m) * 255)];
  }

  function extractPalette(blob) {
    return new Promise((resolve, reject) => {
      const url = URL.createObjectURL(blob);
      const img = new Image();
      img.onload = () => {
        try {
          const size = 64;
          const canvas = document.createElement("canvas");
          canvas.width = size;
          canvas.height = size;
          const ctx = canvas.getContext("2d", { willReadFrequently: true });
          ctx.drawImage(img, 0, 0, size, size);
          const { data } = ctx.getImageData(0, 0, size, size);

          const buckets = new Map();
          let lumaSum = 0, count = 0;

          for (let i = 0; i < data.length; i += 4) {
            if (data[i + 3] < 128) continue;
            const r = data[i], g = data[i + 1], b = data[i + 2];
            lumaSum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            count++;
            const [h, s, l] = rgbToHsl(r, g, b);
            if (l < 10 || l > 92) continue;
            const hBin = Math.floor(h / 15) * 15;
            const key = `${hBin}_${Math.floor(s / 20) * 20}`;
            const bucket = buckets.get(key) || { w: 0, r: 0, g: 0, b: 0, n: 0, h: hBin };
            bucket.w += 1 + (s / 25) * 2.2;
            bucket.r += r; bucket.g += g; bucket.b += b; bucket.n += 1;
            buckets.set(key, bucket);
          }

          const avgLuma = count > 0 ? lumaSum / count : 110;
          const sorted = Array.from(buckets.values()).sort((a, b) => b.w - a.w);
          let pRgb = [138, 124, 246];
          let sRgb = [99, 102, 241];

          if (sorted.length > 0) {
            const top = sorted[0];
            const [th, ts, tl] = rgbToHsl(top.r / top.n, top.g / top.n, top.b / top.n);
            pRgb = hslToRgb(th, Math.max(48, Math.min(86, ts)), Math.max(58, Math.min(72, tl)));
            const sec = sorted.find((x) => Math.abs(x.h - top.h) >= 30 && Math.abs(x.h - top.h) <= 330);
            if (sec) {
              const [sh, ss, sl] = rgbToHsl(sec.r / sec.n, sec.g / sec.n, sec.b / sec.n);
              sRgb = hslToRgb(sh, Math.max(42, Math.min(82, ss)), Math.max(54, Math.min(70, sl)));
            } else {
              sRgb = hslToRgb(th + 28, Math.max(45, Math.min(82, ts)), 60);
            }
          }

          const [ph, ps] = rgbToHsl(pRgb[0], pRgb[1], pRgb[2]);
          const dRgb = hslToRgb(ph, Math.min(90, ps + 8), 46);
          const bgRgb = hslToRgb(ph, Math.min(28, Math.max(10, ps * 0.35)), 11);
          const cardRgb = hslToRgb(ph, Math.min(26, Math.max(8, ps * 0.3)), 15);
          const brdRgb = hslToRgb(ph, Math.min(45, Math.max(18, ps * 0.55)), 74);
          const alpha = avgLuma > 155 ? 0.48 : avgLuma > 95 ? 0.34 : 0.22;

          const vars = {
            "--accent": `rgb(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]})`,
            "--accent-primary": `rgb(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]})`,
            "--accent-deep": `rgb(${dRgb[0]}, ${dRgb[1]}, ${dRgb[2]})`,
            "--accent-grad": `linear-gradient(135deg, rgb(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]}), rgb(${dRgb[0]}, ${dRgb[1]}, ${dRgb[2]}))`,
            "--accent-shadow": `rgba(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]}, 0.42)`,
            "--accent-secondary": `rgb(${sRgb[0]}, ${sRgb[1]}, ${sRgb[2]})`,
            "--accent-soft": `rgba(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]}, 0.22)`,
            "--card-bg": `rgba(${cardRgb[0]}, ${cardRgb[1]}, ${cardRgb[2]}, 0.72)`,
            "--surface-card": `rgba(${cardRgb[0]}, ${cardRgb[1]}, ${cardRgb[2]}, 0.72)`,
            "--glass-bg": `rgba(${bgRgb[0]}, ${bgRgb[1]}, ${bgRgb[2]}, 0.68)`,
            "--glass-border": `rgba(${brdRgb[0]}, ${brdRgb[1]}, ${brdRgb[2]}, 0.24)`,
            "--text-main": "#f4f6fb",
            "--text-muted": "rgba(226, 232, 246, 0.76)",
            "--custom-scrim": `linear-gradient(180deg, rgba(${bgRgb[0]}, ${bgRgb[1]}, ${bgRgb[2]}, ${alpha}) 0%, rgba(${bgRgb[0]}, ${bgRgb[1]}, ${bgRgb[2]}, ${(alpha + 0.14).toFixed(2)}) 100%)`,
            "--swatches": [
              `rgb(${pRgb[0]}, ${pRgb[1]}, ${pRgb[2]})`,
              `rgb(${sRgb[0]}, ${sRgb[1]}, ${sRgb[2]})`,
              `rgb(${dRgb[0]}, ${dRgb[1]}, ${dRgb[2]})`,
            ],
          };
          URL.revokeObjectURL(url);
          resolve(vars);
        } catch (err) {
          URL.revokeObjectURL(url);
          reject(err);
        }
      };
      img.onerror = (e) => { URL.revokeObjectURL(url); reject(e); };
      img.src = url;
    });
  }

  function ensureLayers() {
    if (!document.body) return null;
    let bg = document.getElementById("misty-custom-bg-layer");
    if (!bg) {
      bg = document.createElement("div");
      bg.id = "misty-custom-bg-layer";
      document.body.prepend(bg);
    }
    let scrim = document.getElementById("misty-custom-bg-scrim");
    if (!scrim) {
      scrim = document.createElement("div");
      scrim.id = "misty-custom-bg-scrim";
      document.body.prepend(scrim);
    }
    return { bg, scrim };
  }

  function applyPalette(pal) {
    if (!pal || document.documentElement.dataset.theme !== THEME_ID) return;
    const root = document.documentElement;
    for (const [k, v] of Object.entries(pal)) {
      if (k.startsWith("--") && typeof v === "string") {
        root.style.setProperty(k, v);
      }
    }
    const layers = ensureLayers();
    if (layers && pal["--custom-scrim"]) {
      layers.scrim.style.background = pal["--custom-scrim"];
    }
  }

  function clearPalette() {
    const root = document.documentElement;
    ["--accent", "--accent-primary", "--accent-deep", "--accent-grad", "--accent-shadow", "--accent-secondary", "--accent-soft",
     "--card-bg", "--surface-card", "--glass-bg", "--glass-border", "--text-main", "--text-muted", "--custom-scrim"
    ].forEach((k) => root.style.removeProperty(k));
  }

  function ensureCustomThemeCard() {
    const existing = document.querySelector(`.theme-option[data-theme-id="${THEME_ID}"]`);
    const sample = document.querySelector(".theme-option");
    if (!existing && sample && sample.parentElement) {
      const clone = sample.cloneNode(true);
      clone.dataset.themeId = THEME_ID;
      clone.setAttribute("data-theme-id", THEME_ID);
      clone.classList.remove("active");
      const titleEl = clone.querySelector("strong, h4, .theme-title, .theme-name");
      if (titleEl) {
        titleEl.textContent = "Misty Stage Custom";
      } else {
        const walker = document.createTreeWalker(clone, NodeFilter.SHOW_TEXT);
        let node;
        while ((node = walker.nextNode())) {
          if (node.nodeValue && node.nodeValue.trim().length > 0) {
            node.nodeValue = "Misty Stage Custom";
            break;
          }
        }
      }
      clone.onclick = () => {
        if (typeof applyTheme === "function") applyTheme(THEME_ID);
        else {
          document.documentElement.dataset.theme = THEME_ID;
          syncCustomTheme();
        }
      };
      sample.parentElement.appendChild(clone);
    }
  }

  function ensurePanel() {
    ensureCustomThemeCard();
    const card = document.querySelector(`.theme-option[data-theme-id="${THEME_ID}"]`);
    const grid = card ? card.parentElement : null;
    if (!grid) return null;

    let panel = document.getElementById("misty-custom-panel");
    if (!panel) {
      panel = document.createElement("div");
      panel.id = "misty-custom-panel";
      panel.className = "misty-custom-panel";

      const top = document.createElement("div");
      top.className = "misty-custom-top";

      const thumb = document.createElement("div");
      thumb.id = "misty-custom-thumb";
      thumb.className = "misty-custom-thumb";
      thumb.textContent = "MISTY";

      const metaBox = document.createElement("div");
      metaBox.className = "misty-custom-meta";

      const title = document.createElement("div");
      title.className = "misty-custom-title";
      title.textContent = "Misty Stage Custom — свой фон и авто-палитра";

      const sub = document.createElement("div");
      sub.id = "misty-custom-filename";
      sub.className = "misty-custom-sub";
      sub.textContent = "Стандартный фон Misty Stage (выберите JPG, PNG, WebP или GIF)";

      const dots = document.createElement("div");
      dots.id = "misty-palette-dots";
      dots.className = "misty-palette-dots";

      metaBox.appendChild(title);
      metaBox.appendChild(sub);
      metaBox.appendChild(dots);
      top.appendChild(thumb);
      top.appendChild(metaBox);

      const actions = document.createElement("div");
      actions.className = "misty-custom-actions";

      const fileInput = document.createElement("input");
      fileInput.id = "misty-custom-file-input";
      fileInput.type = "file";
      fileInput.accept = ".jpg,.jpeg,.png,.webp,.gif,image/jpeg,image/png,image/webp,image/gif";
      fileInput.style.display = "none";

      const pickBtn = document.createElement("button");
      pickBtn.type = "button";
      pickBtn.className = "btn-soft";
      pickBtn.style.cssText = "padding:8px 14px; font-size:12px;";
      pickBtn.textContent = "🖼 Выбрать фон (JPG / PNG / WebP / GIF)";
      pickBtn.onclick = () => fileInput.click();

      const resetBtn = document.createElement("button");
      resetBtn.id = "misty-custom-reset-btn";
      resetBtn.type = "button";
      resetBtn.className = "btn-danger-soft";
      resetBtn.style.cssText = "padding:8px 12px; font-size:12px; display:none;";
      resetBtn.textContent = "↺ Сбросить фон";
      resetBtn.onclick = async () => {
        await deleteWallpaper();
        localStorage.removeItem(PAL_LS_KEY);
        localStorage.removeItem(META_LS_KEY);
        if (currentBgUrl) {
          URL.revokeObjectURL(currentBgUrl);
          currentBgUrl = null;
        }
        await syncCustomTheme();
      };

      fileInput.onchange = async () => {
        const file = fileInput.files && fileInput.files[0];
        if (!file) return;
        if (document.documentElement.dataset.theme !== THEME_ID) {
          fileInput.value = "";
          return;
        }
        pickBtn.disabled = true;
        pickBtn.textContent = "Подбор палитры...";
        try {
          const pal = await extractPalette(file);
          await saveWallpaper(file, file.name);
          localStorage.setItem(PAL_LS_KEY, JSON.stringify(pal));
          localStorage.setItem(META_LS_KEY, JSON.stringify({ fileName: file.name }));
          await syncCustomTheme();
        } catch (err) {
          console.error("Ошибка загрузки фона:", err);
        } finally {
          pickBtn.disabled = false;
          pickBtn.textContent = "🖼 Выбрать фон (JPG / PNG / WebP / GIF)";
          fileInput.value = "";
        }
      };

      actions.appendChild(fileInput);
      actions.appendChild(pickBtn);
      actions.appendChild(resetBtn);
      panel.appendChild(top);
      panel.appendChild(actions);
      grid.insertAdjacentElement("afterend", panel);
    }
    return panel;
  }

  function updatePanelUi(meta, pal) {
    const panel = ensurePanel();
    if (!panel) return;
    const active = document.documentElement.dataset.theme === THEME_ID;
    panel.classList.toggle("visible", active);

    const thumb = document.getElementById("misty-custom-thumb");
    const sub = document.getElementById("misty-custom-filename");
    const dots = document.getElementById("misty-palette-dots");
    const resetBtn = document.getElementById("misty-custom-reset-btn");

    if (thumb) {
      if (currentBgUrl) {
        thumb.style.backgroundImage = `url("${currentBgUrl}")`;
        thumb.textContent = "";
      } else {
        thumb.style.backgroundImage = "";
        thumb.textContent = "MISTY";
      }
    }
    if (sub) {
      sub.textContent = meta && meta.fileName
        ? meta.fileName
        : "Стандартный фон Misty Stage (выберите JPG, PNG, WebP или GIF)";
    }
    if (resetBtn) {
      resetBtn.style.display = meta && meta.fileName ? "inline-flex" : "none";
    }
    if (dots) {
      dots.innerHTML = "";
      const swatches = pal && Array.isArray(pal["--swatches"]) ? pal["--swatches"] : [];
      for (const c of swatches) {
        const dot = document.createElement("span");
        dot.className = "misty-palette-dot";
        dot.style.background = c;
        dots.appendChild(dot);
      }
    }
  }

  async function syncCustomTheme() {
    const gen = ++syncGen;
    try {
      ensureCustomThemeCard();
      const active = document.documentElement.dataset.theme === THEME_ID;
      const layers = ensureLayers();

      if (!active) {
        if (layers) {
          layers.bg.style.backgroundImage = "";
          layers.bg.classList.remove("has-image");
          layers.scrim.classList.remove("has-image");
        }
        document.documentElement.classList.remove("has-misty-custom-bg");
        if (document.body) document.body.classList.remove("has-misty-custom-bg");
        clearPalette();
        if (currentBgUrl) {
          URL.revokeObjectURL(currentBgUrl);
          currentBgUrl = null;
        }
        updatePanelUi(null, null);
        return;
      }

      let pal = null;
      let meta = null;
      try {
        pal = JSON.parse(localStorage.getItem(PAL_LS_KEY) || "null");
        meta = JSON.parse(localStorage.getItem(META_LS_KEY) || "null");
      } catch (_) {}

      if (pal) applyPalette(pal);

      const rec = await loadWallpaper();
      if (gen !== syncGen || document.documentElement.dataset.theme !== THEME_ID) return;
      if (rec && rec.blob && layers) {
        if (currentBgUrl) URL.revokeObjectURL(currentBgUrl);
        currentBgUrl = URL.createObjectURL(rec.blob);
        layers.bg.style.backgroundImage = `url("${currentBgUrl}")`;
        layers.bg.classList.add("has-image");
        layers.scrim.classList.add("has-image");
        document.documentElement.classList.add("has-misty-custom-bg");
        if (document.body) document.body.classList.add("has-misty-custom-bg");
        if (!pal) {
          pal = await extractPalette(rec.blob);
          localStorage.setItem(PAL_LS_KEY, JSON.stringify(pal));
          applyPalette(pal);
        }
        meta = { fileName: rec.fileName || "custom-wallpaper" };
        localStorage.setItem(META_LS_KEY, JSON.stringify(meta));
      } else if (layers) {
        layers.bg.style.backgroundImage = "";
        layers.bg.classList.remove("has-image");
        layers.scrim.classList.remove("has-image");
        document.documentElement.classList.remove("has-misty-custom-bg");
        if (document.body) document.body.classList.remove("has-misty-custom-bg");
        clearPalette();
        pal = null;
        meta = null;
      }
      updatePanelUi(meta, pal);
    } catch (err) {
      console.error("Misty Stage Custom sync error:", err);
    }
  }
  window.__syncMistyCustomTheme = syncCustomTheme;

  function init() {
    ensureCustomThemeCard();
    ensurePanel();
    syncCustomTheme();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
