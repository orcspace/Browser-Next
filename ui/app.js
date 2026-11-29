// QBrowser interface. Talks to the core through window.ipc and exposes
// window.QB for mods (see docs/MODS.md).
"use strict";

// ── Icons (Lucide, ISC license) ──────────────────────────────────────────
const ICONS = {
  earth: '<path d="M21.54 15H17a2 2 0 0 0-2 2v4.54"/><path d="M7 3.34V5a3 3 0 0 0 3 3a2 2 0 0 1 2 2c0 1.1.9 2 2 2a2 2 0 0 0 2-2c0-1.1.9-2 2-2h3.17"/><path d="M11 21.95V18a2 2 0 0 0-2-2a2 2 0 0 1-2-2v-1a2 2 0 0 0-2-2H2.05"/><circle cx="12" cy="12" r="10"/>',
  arrowLeft: '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
  arrowRight: '<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>',
  rotate: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  x: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  settings: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
  puzzle: '<path d="M15.39 4.39a1 1 0 0 0 1.68-.474 2.5 2.5 0 1 1 3.014 3.015 1 1 0 0 0-.474 1.68l1.683 1.682a2.414 2.414 0 0 1 0 3.414L19.61 15.39a1 1 0 0 1-1.68-.474 2.5 2.5 0 1 0-3.014 3.015 1 1 0 0 1 .474 1.68l-1.683 1.682a2.414 2.414 0 0 1-3.414 0L8.61 19.61a1 1 0 0 0-1.68.474 2.5 2.5 0 1 1-3.014-3.015 1 1 0 0 0 .474-1.68l-1.683-1.682a2.414 2.414 0 0 1 0-3.414L4.39 8.61a1 1 0 0 1 1.68.474 2.5 2.5 0 1 0 3.014-3.015 1 1 0 0 1-.474-1.68l1.683-1.682a2.414 2.414 0 0 1 3.414 0z"/>',
  search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
  pin: '<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>',
  pinOff: '<path d="M12 17v5"/><path d="M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89"/><path d="m2 2 20 20"/><path d="M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11"/>',
  copy: '<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>',
  globe: '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>',
  folder: '<path d="m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2"/>',
  trash: '<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>',
  panelLeft: '<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>',
  history: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>',
  lock: '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
  minus: '<path d="M5 12h14"/>',
  square: '<rect width="18" height="18" x="3" y="3" rx="2"/>',
};
const svg = (name, size = 16) =>
  `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${ICONS[name] || ICONS.globe}</svg>`;

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const send = (cmd, data = {}) => window.ipc.postMessage(JSON.stringify({ cmd, ...data }));
const host = (u) => { try { return new URL(u).host.replace(/^www\./, ""); } catch { return u || ""; } };

function fillIcons(root = document) {
  for (const el of $$("[data-icon]", root)) {
    if (!el.dataset.filled) { el.insertAdjacentHTML("afterbegin", svg(el.dataset.icon, el.classList.contains("logo") ? 56 : 16)); el.dataset.filled = 1; }
  }
}

function favicon(t, size = 16) {
  if (t.loading && size === 16) return '<div class="spin"></div>';
  if (t.favicon && !t.favicon.startsWith("about:"))
    return `<img src="${esc(t.favicon)}" width="${size}" height="${size}" onerror="this.outerHTML=QB.icon('globe',${size})">`;
  return svg("globe", size);
}

// ── State ────────────────────────────────────────────────────────────────
const S = { tabs: [], active: null, config: null, meta: null, layout: {}, backdrop: false };
const listeners = {};
const commands = [];

const app = $("#app");

// ── Messages from the core ───────────────────────────────────────────────
function recv(m) {
  switch (m.type) {
    case "config": S.config = m.config; applyConfig(); if (settingsOpen()) renderSettings(); break;
    case "meta": S.meta = m; applyModPrefs(); if (settingsOpen()) renderSettings(); break;
    case "backdrop": S.backdrop = m.ok; applyConfig(); break;
    case "tabs": S.tabs = m.tabs; S.active = m.active; renderTabs(); break;
    case "layout":
      S.layout = m;
      app.classList.toggle("collapsed", !!m.collapsed);
      app.classList.toggle("fullscreen", !!m.fullscreen);
      reportBounds();
      break;
    case "window": app.classList.toggle("maximized", !!m.maximized); break;
    case "palette": openPalette(m.mode, m.text); break;
    case "settings": openSettings(); break;
    case "snapshot": showSnapshot(m.data); break;
    case "overlay_closed": hideOverlay(); break;
    case "history": paletteHistory(m.seq, m.items); break;
    case "suggest": paletteSuggest(m.seq, m.items); break;
    case "toast": toast(m.text); break;
    case "reload_mods":
      if (m.js) location.reload();
      else $("#mods-css").href = "mods.css?" + Date.now();
      break;
  }
  for (const fn of listeners[m.type] || []) { try { fn(m); } catch (e) { console.error(e); } }
}

// ── Config → CSS ─────────────────────────────────────────────────────────
function hexA(hex, a) {
  const h = (hex || "#121212").replace("#", "");
  const n = (i) => parseInt(h.substr(i, 2), 16) || 18;
  return `rgba(${n(0)},${n(2)},${n(4)},${a})`;
}

function isLight(hex) {
  const h = (hex || "").replace("#", "");
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(h.substr(i, 2), 16) || 0);
  return 0.299 * r + 0.587 * g + 0.114 * b > 165;
}

const ACCENTS = ["#5e8f4e", "#3d8bfd", "#8b5cf6", "#e05297", "#f0643c", "#e8b339", "#2bb3a3", "#9aa0a6"];

function applyConfig() {
  const c = S.config; if (!c) return;
  const a = c.appearance, r = document.documentElement.style;
  const transparent = a.style === "transparent" && S.backdrop;
  r.setProperty("--bg", transparent ? hexA(a.background, Math.min(1, Math.max(0, a.opacity))) : a.background);
  r.setProperty("--bg-solid", a.background);
  r.setProperty("--accent", a.accent);
  r.setProperty("--accent-text", isLight(a.accent) ? "#141414" : "#ffffff");
  r.setProperty("--sidebar-w", a.sidebar_width + "px");
  r.setProperty("--margin", a.content_margin + "px");
  r.setProperty("--radius", a.corner_radius + "px");
  if (a.font) r.setProperty("--font", `"${a.font}", "Segoe UI", system-ui, sans-serif`); else r.removeProperty("--font");
  document.documentElement.dataset.style = a.style;
  document.documentElement.dataset.controls = a.window_controls === "windows" ? "windows" : "mac";
  reportBounds();
}

// Mod preferences become CSS variables and data attributes on <html>:
//   --mod-<id>-<key>   and   data-mod-<id>-<key>="value"
function applyModPrefs() {
  const root = document.documentElement;
  for (const at of [...root.attributes]) if (at.name.startsWith("data-mod-")) root.removeAttribute(at.name);
  for (const m of S.meta?.mods || []) {
    if (!m.enabled) continue;
    for (const [k, v] of Object.entries(m.values || {})) {
      const name = `${m.id}-${k}`.toLowerCase().replace(/[^a-z0-9-]/g, "-");
      root.style.setProperty(`--mod-${name}`, typeof v === "number" ? String(v) : String(v ?? ""));
      root.setAttribute(`data-mod-${name}`, String(v ?? ""));
    }
  }
}

// ── Page placement: the core puts the page exactly over #content ─────────
let lastBounds = "";
function reportBounds() {
  const el = $("#content");
  const r = el.getBoundingClientRect();
  const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0;
  const b = { x: r.left, y: r.top, w: r.width, h: r.height, radius };
  const key = JSON.stringify(b);
  if (key === lastBounds) return;
  lastBounds = key;
  send("bounds", b);
}
new ResizeObserver(() => reportBounds()).observe($("#content"));
addEventListener("resize", reportBounds);
$("#sidebar").addEventListener("transitionend", reportBounds);

// ── Sidebar rendering ────────────────────────────────────────────────────
function activeTab() { return S.tabs.find((t) => t.id === S.active); }

function renderTabs() {
  const pinned = S.tabs.filter((t) => t.pinned);
  const list = S.tabs.filter((t) => !t.pinned);

  $("#pinned").innerHTML = pinned.map((t) =>
    `<button class="tile${t.id === S.active ? " active" : ""}${t.loaded ? "" : " unloaded"}" data-id="${t.id}" draggable="true" title="${esc(t.title || t.url)}">${favicon(t, 20)}</button>`).join("");

  $("#tabs").innerHTML = list.map((t) =>
    `<div class="row tab${t.id === S.active ? " active" : ""}${t.loaded ? "" : " unloaded"}" data-id="${t.id}" draggable="true" title="${esc(t.title || t.url)}">
      <span class="ico">${favicon(t)}</span>
      <span class="label">${esc(t.title || host(t.url) || "Новая вкладка")}</span>
      <button class="close" data-close="${t.id}" title="Закрыть (Ctrl+W)">${svg("x", 14)}</button>
    </div>`).join("");

  const a = activeTab();
  $("#url-text").textContent = a ? (a.url.startsWith("about:") ? "" : host(a.url) || a.url) : "";
  $("#url-secure").classList.toggle("on", !!a && a.url.startsWith("https://"));
  $("#btn-back").disabled = !a?.back;
  $("#btn-forward").disabled = !a?.fwd;
  app.classList.toggle("has-page", !!a);
  $(".row.tab.active")?.scrollIntoView({ block: "nearest" });
}

// Tab clicks, closing, context menu.
document.addEventListener("click", (e) => {
  const close = e.target.closest("[data-close]");
  if (close) { send("close_tab", { id: +close.dataset.close }); return; }
  const tab = e.target.closest("#tabs .tab, #pinned .tile");
  if (tab) { send("activate", { id: +tab.dataset.id }); return; }
});
document.addEventListener("auxclick", (e) => {
  const tab = e.target.closest("#tabs .tab");
  if (tab && e.button === 1) send("close_tab", { id: +tab.dataset.id });
});
document.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  const tab = e.target.closest("#tabs .tab, #pinned .tile");
  if (tab) tabMenu(+tab.dataset.id, e.clientX, e.clientY);
});

function tabMenu(id, x, y) {
  const t = S.tabs.find((t) => t.id === id); if (!t) return;
  showMenu(x, y, [
    t.pinned ? { icon: "pinOff", label: "Открепить", run: () => send("pin", { id, pinned: false }) }
             : { icon: "pin", label: "Закрепить сверху", run: () => send("pin", { id, pinned: true }) },
    { icon: "copy", label: "Дублировать", run: () => send("duplicate", { id }) },
    { icon: "copy", label: "Копировать ссылку", run: () => navigator.clipboard.writeText(t.url) },
    ...(t.loaded && t.id !== S.active ? [{ icon: "history", label: "Выгрузить из памяти", run: () => send("unload", { id }) }] : []),
    null,
    { icon: "x", label: t.pinned ? "Закрыть (оставить плитку)" : "Закрыть", run: () => send("close_tab", { id }) },
  ]);
}

function showMenu(x, y, items) {
  const m = $("#menu");
  m.innerHTML = items.map((it, i) => it ? `<button class="row" data-i="${i}"><span class="ico">${svg(it.icon)}</span><span class="label">${esc(it.label)}</span></button>` : "<hr>").join("");
  m.hidden = false;
  // Keep the menu inside the sidebar so it is not hidden behind the page.
  const side = $("#sidebar").getBoundingClientRect();
  const w = m.offsetWidth, h = m.offsetHeight;
  const maxX = app.classList.contains("collapsed") ? innerWidth - w - 4 : Math.max(side.right - w - 4, 4);
  m.style.left = Math.min(x, maxX) + "px";
  m.style.top = Math.min(y, innerHeight - h - 8) + "px";
  if (app.classList.contains("collapsed")) { app.classList.add("overlaid"); send("overlay", { open: true }); }
  m.onclick = (e) => {
    const b = e.target.closest("[data-i]"); if (!b) return;
    hideMenu(); items[+b.dataset.i].run();
  };
}
function hideMenu() {
  if ($("#menu").hidden) return;
  $("#menu").hidden = true;
  if (app.classList.contains("collapsed") && $("#overlay").hidden) send("overlay", { open: false });
}
document.addEventListener("mousedown", (e) => { if (!e.target.closest("#menu")) hideMenu(); }, true);

// Drag & drop: reorder the list, drop on the tiles to pin, on the list to unpin.
let dragId = null;
document.addEventListener("dragstart", (e) => {
  const el = e.target.closest("[data-id]"); if (!el) return;
  dragId = +el.dataset.id; el.classList.add("dragging");
  e.dataTransfer.effectAllowed = "move";
  $("#pinned").classList.add("drop-target");
});
document.addEventListener("dragend", () => {
  dragId = null;
  $$(".dragging, .drop-before").forEach((x) => x.classList.remove("dragging", "drop-before"));
  $("#pinned").classList.remove("drop-target");
});
document.addEventListener("dragover", (e) => {
  if (dragId == null) return;
  if (e.target.closest("#pinned, #tabs, #new-tab")) e.preventDefault();
  $$(".drop-before").forEach((x) => x.classList.remove("drop-before"));
  e.target.closest("#tabs .tab")?.classList.add("drop-before");
});
document.addEventListener("drop", (e) => {
  if (dragId == null) return;
  e.preventDefault();
  const t = S.tabs.find((t) => t.id === dragId);
  if (e.target.closest("#pinned")) { if (!t.pinned) send("pin", { id: dragId, pinned: true }); return; }
  const before = e.target.closest("#tabs .tab");
  const pinnedCount = S.tabs.filter((x) => x.pinned).length;
  if (t.pinned) send("pin", { id: dragId, pinned: false });
  let to = S.tabs.length;
  if (before) {
    to = S.tabs.findIndex((x) => x.id === +before.dataset.id);
    const from = S.tabs.findIndex((x) => x.id === dragId);
    if (from < to) to -= 1;
  }
  send("move", { id: dragId, to: Math.max(to, t.pinned ? pinnedCount - 1 : pinnedCount) });
});

// ── Window: drag, controls, resize edges ─────────────────────────────────
document.addEventListener("mousedown", (e) => {
  if (e.button !== 0) return;
  const edge = e.target.closest("[data-edge]");
  if (edge) { send("resize", { dir: edge.dataset.edge }); return; }
  if (e.target.matches("[data-drag]")) {
    if (e.detail === 2) send("maximize"); else send("drag");
  }
});
for (const b of $$("[data-win]")) b.onclick = () => send(b.dataset.win);
$("#btn-back").onclick = () => send("back");
$("#btn-forward").onclick = () => send("forward");
$("#btn-reload").onclick = () => send("reload");
$("#urlbar").onclick = () => QB.action("open_location");
$("#new-tab").onclick = () => QB.action("new_tab");
$("#btn-settings").onclick = () => openSettings();
$("#btn-extensions").onclick = () => openSettings("extensions");
$("#btn-collapse").onclick = () => QB.action("toggle_sidebar");

// ── Keyboard: same shortcuts as inside pages ─────────────────────────────
const KEY_CODES = { comma: "Comma", period: "Period", minus: "Minus", equal: "Equal", plus: "Equal", slash: "Slash", tab: "Tab", enter: "Enter", esc: "Escape", escape: "Escape", space: "Space", left: "ArrowLeft", right: "ArrowRight", up: "ArrowUp", down: "ArrowDown", pageup: "PageUp", pagedown: "PageDown", home: "Home", end: "End", delete: "Delete" };
function comboMatches(spec, e) {
  const parts = spec.split("+").map((p) => p.trim().toLowerCase());
  const key = parts.filter((p) => !["ctrl", "control", "shift", "alt"].includes(p))[0];
  if (!key) return false;
  const want = { ctrl: parts.includes("ctrl") || parts.includes("control"), shift: parts.includes("shift"), alt: parts.includes("alt") };
  if (want.ctrl !== e.ctrlKey || want.shift !== e.shiftKey || want.alt !== e.altKey) return false;
  const code = KEY_CODES[key] || (/^f\d+$/.test(key) ? key.toUpperCase() : /^\d$/.test(key) ? "Digit" + key : /^[a-z]$/.test(key) ? "Key" + key.toUpperCase() : "");
  return e.code === code;
}
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (!$("#menu").hidden) { hideMenu(); return; }
    if ($("#dialog")) { $("#dialog").remove(); return; }
    if (!$("#overlay").hidden) { closeOverlay(); return; }
  }
  const keys = S.config?.keys || {};
  for (const [action, spec] of Object.entries(keys)) {
    if (spec && comboMatches(spec, e)) { e.preventDefault(); QB.action(action); return; }
  }
  // Block the engine's own shortcuts inside the interface (reload, print, find…).
  if (e.ctrlKey && /^Key[RPFSUOGJHN]$/.test(e.code)) e.preventDefault();
});

// ── Overlay: the page is replaced by its snapshot while panels are open ──
function requestOverlay() {
  if (!$("#overlay").hidden) return;
  app.classList.add("overlaid");
  $("#overlay").hidden = false;
  send("overlay", { open: true });
}
function showSnapshot(data) {
  const img = $("#snapshot");
  if (!data) { send("overlay_ready"); return; }
  img.onload = () => requestAnimationFrame(() => send("overlay_ready"));
  img.src = data;
}
function closeOverlay() { send("overlay", { open: false }); }
function hideOverlay() {
  $("#overlay").hidden = true;
  $("#palette").hidden = true;
  $("#settings").hidden = true;
  $("#dialog")?.remove();
  app.classList.remove("overlaid");
  $("#snapshot").removeAttribute("src");
}
$("#overlay").addEventListener("mousedown", (e) => { if (e.target.id === "overlay") closeOverlay(); });

// ── Command palette (Ctrl+T / Ctrl+L / Ctrl+Shift+P) ─────────────────────
const P = { mode: "new", engine: null, seq: 0, sel: 0, rows: [], history: [], suggest: [] };
const input = $("#p-input");

function engines() { return S.config?.search?.engines || []; }
function defaultEngine() { const s = S.config?.search; return engines().find((e) => e.keyword === s?.default) || engines()[0]; }

function openPalette(mode = "new", text = "") {
  P.mode = mode; P.engine = null; P.history = []; P.suggest = []; P.sel = 0;
  $("#settings").hidden = true;
  $("#palette").hidden = false;
  requestOverlay();
  input.value = mode === "command" ? ">" : (text && !text.startsWith("about:") ? text : "");
  renderEngine();
  input.focus();
  input.select();
  update();
}

function renderEngine() {
  const el = $("#p-engine");
  el.hidden = !P.engine;
  el.textContent = P.engine?.name || "";
  input.placeholder = P.engine ? `Поиск в ${P.engine.name}` : "Поиск или адрес";
}

function looksLikeUrl(s) {
  if (/\s/.test(s)) return false;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(s) || /^(about|file|data|chrome-extension):/i.test(s)) return true;
  return /^(localhost|\d{1,3}(\.\d{1,3}){3}|[\w-]+(\.[\w-]+)*\.[a-z]{2,}|[\w-]+\.[a-z]{2,})(:\d+)?([/?#].*)?$/i.test(s);
}
function toUrl(s) {
  if (/^[a-z][a-z0-9+.-]*:/i.test(s)) return s;
  return (/^(localhost|\d{1,3}(\.\d{1,3}){3})/.test(s) ? "http://" : "https://") + s;
}
function searchUrl(engine, q) { return engine.url.replace("%s", encodeURIComponent(q)); }

input.addEventListener("input", () => {
  // "y котики" or "@youtube котики" switches the engine.
  if (!P.engine && P.mode !== "command") {
    const m = input.value.match(/^@?(\S+)\s(.*)$/s);
    if (m) {
      const k = m[1].toLowerCase();
      const e = engines().find((e) => e.keyword.toLowerCase() === k || (input.value.startsWith("@") && e.name.toLowerCase().startsWith(k)));
      if (e) { P.engine = e; input.value = m[2]; renderEngine(); }
    }
  }
  P.sel = 0;
  update();
});

input.addEventListener("keydown", (e) => {
  if (e.key === "Backspace" && P.engine && input.selectionStart === 0 && input.selectionEnd === 0) {
    P.engine = null; renderEngine(); update(); e.preventDefault();
  } else if (e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey)) {
    P.sel = Math.min(P.sel + 1, P.rows.length - 1); paint(); e.preventDefault();
  } else if (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey)) {
    P.sel = Math.max(P.sel - 1, 0); paint(); e.preventDefault();
  } else if (e.key === "Enter") {
    e.preventDefault();
    const row = P.rows[P.sel]; if (row) runRow(row, e.altKey || e.shiftKey);
  }
  e.stopPropagation();
  if (e.key === "Escape") closeOverlay();
});

function update() {
  const q = input.value.trim();
  if (P.mode === "command" || q.startsWith(">")) { P.rows = commandRows(q.replace(/^>\s*/, "")); paint(); return; }
  P.seq++;
  if (q) send("query", { q, engine: (P.engine || defaultEngine())?.keyword || "", seq: P.seq });
  else { P.history = []; P.suggest = []; }
  build();
}
function paletteHistory(seq, items) { if (seq === P.seq) { P.history = items; build(); } }
function paletteSuggest(seq, items) { if (seq === P.seq) { P.suggest = items; build(); } }

function build() {
  const q = input.value.trim();
  const eng = P.engine || defaultEngine();
  const rows = [];
  if (q) {
    if (!P.engine && looksLikeUrl(q)) rows.push({ icon: "globe", title: q, hint: "Открыть", url: toUrl(q) });
    if (eng) rows.push({ icon: "search", title: q, hint: `Поиск в ${eng.name}`, url: searchUrl(eng, q) });
    if (!P.engine) {
      const ql = q.toLowerCase();
      for (const e of engines()) {
        if (e.keyword.toLowerCase() === ql || (ql.length > 1 && e.name.toLowerCase().startsWith(ql)))
          rows.push({ icon: "search", title: `${e.name}`, hint: `введите «${e.keyword} » и запрос`, engine: e });
      }
      for (const t of S.tabs) {
        if (t.id !== S.active && ((t.title || "").toLowerCase().includes(ql) || t.url.toLowerCase().includes(ql)))
          rows.push({ fav: t, title: t.title || host(t.url), hint: "Перейти на вкладку", tab: t.id });
      }
    }
    for (const s of P.suggest) if (s.toLowerCase() !== q.toLowerCase()) rows.push({ icon: "search", title: s, hint: eng ? `Поиск в ${eng.name}` : "", url: eng && searchUrl(eng, s) });
    if (!P.engine) for (const h of P.history) rows.push({ icon: "history", title: h.title || host(h.url), hint: h.url, url: h.url });
  }
  P.rows = rows.slice(0, 12);
  P.sel = Math.min(P.sel, Math.max(P.rows.length - 1, 0));
  paint();
}

function paint() {
  $("#p-results").innerHTML = P.rows.map((r, i) =>
    `<div class="result${i === P.sel ? " sel" : ""}" data-i="${i}"><span class="ico">${r.fav ? favicon(r.fav) : svg(r.icon)}</span><span class="t">${esc(r.title)}</span><span class="h">${esc(r.hint)}</span></div>`).join("");
  $("#p-results .sel")?.scrollIntoView({ block: "nearest" });
}
$("#p-results").addEventListener("mousedown", (e) => {
  const r = e.target.closest("[data-i]"); if (!r) return;
  e.preventDefault(); runRow(P.rows[+r.dataset.i], e.ctrlKey);
});

function runRow(row, alt) {
  if (row.engine) { P.engine = row.engine; input.value = ""; renderEngine(); update(); return; }
  if (row.tab) { closeOverlay(); send("activate", { id: row.tab }); return; }
  if (row.run) { closeOverlay(); row.run(); return; }
  if (!row.url) return;
  const newTab = P.mode === "new" || (P.mode === "current" && alt) || !S.active;
  send("open", { url: row.url, new_tab: newTab });
}

function commandRows(q) {
  const builtin = [
    { title: "Настройки", hint: "Ctrl+,", run: () => openSettings() },
    { title: "Закрепить / открепить вкладку", hint: "Ctrl+D", run: () => QB.action("pin_tab") },
    { title: "Свернуть / развернуть панель", hint: "Ctrl+Alt+B", run: () => QB.action("toggle_sidebar") },
    { title: "Открыть закрытую вкладку", hint: "Ctrl+Shift+T", run: () => QB.action("reopen_tab") },
    { title: "Полный экран", hint: "F11", run: () => QB.action("fullscreen") },
    { title: "Инструменты разработчика", hint: "F12", run: () => send("devtools") },
    { title: "Открыть конфиг", hint: "qbrowser.toml", run: () => send("open_path", { what: "config" }) },
    { title: "Перечитать конфиг и моды", hint: "", run: () => send("reload_config") },
    { title: "Папка модов", hint: "", run: () => send("open_path", { what: "mods" }) },
    { title: "Папка данных", hint: "", run: () => send("open_path", { what: "data" }) },
    { title: "Очистить историю", hint: "", run: () => send("clear_history") },
  ];
  const all = [...builtin, ...commands];
  const ql = q.toLowerCase();
  return all.filter((c) => !ql || c.title.toLowerCase().includes(ql)).map((c) => ({ icon: c.icon || "settings", ...c }));
}

// ── Settings ─────────────────────────────────────────────────────────────
const PAGES = [
  ["look", "Внешний вид", "square"],
  ["tabs", "Вкладки", "copy"],
  ["search", "Поиск", "search"],
  ["data", "Данные", "folder"],
  ["mods", "Моды", "puzzle"],
  ["extensions", "Расширения", "puzzle"],
  ["perf", "Производительность", "rotate"],
  ["keys", "Горячие клавиши", "settings"],
  ["about", "О QBrowser", "earth"],
];
let page = "look";
const settingsOpen = () => !$("#settings").hidden;

function openSettings(p) {
  if (p) page = p;
  $("#palette").hidden = true;
  $("#settings").hidden = false;
  requestOverlay();
  renderSettings();
}

const set = (section, key, value) => send("set", { section, key, value });

function field(label, hint, control) {
  return `<div class="field"><div class="fl">${esc(label)}${hint ? `<small>${hint}</small>` : ""}</div>${control}</div>`;
}
const sw = (on, attrs) => `<button class="switch${on ? " on" : ""}" ${attrs}></button>`;
const seg = (value, options, attrs) => `<div class="seg" ${attrs}>${options.map(([v, l]) => `<button data-v="${esc(v)}" class="${v === value ? "on" : ""}">${esc(l)}</button>`).join("")}</div>`;

function renderSettings() {
  const c = S.config; if (!c) return;
  const el = $("#settings");
  const scroll = $("#s-body")?.scrollTop || 0;
  el.innerHTML = `
    <nav id="s-nav"><h2>Настройки</h2>${PAGES.map(([id, t, ic]) => `<button class="row${id === page ? " active" : ""}" data-page="${id}">${svg(ic)}<span class="label">${t}</span></button>`).join("")}</nav>
    <div id="s-body">${pageHtml(page, c)}</div>
    <button class="icon" id="s-close" title="Закрыть (Esc)">${svg("x")}</button>`;
  $("#s-body").scrollTop = scroll;
}

function pageHtml(p, c) {
  const a = c.appearance, g = c.general, pf = c.performance, m = S.meta || {};
  switch (p) {
    case "look": return `<h3>Внешний вид</h3>
      ${field("Тема", "Прозрачная — размытие того, что под окном. Тёмная — сплошной фон.", seg(a.style, [["transparent", "Прозрачная"], ["dark", "Тёмная"]], 'data-set="appearance.style"'))}
      ${a.style === "transparent" ? field("Эффект", S.backdrop ? "" : "Эффект недоступен в этой версии Windows", seg(a.backdrop, [["acrylic", "Acrylic"], ["mica", "Mica"], ["tabbed", "Tabbed"]], 'data-set="appearance.backdrop"')) : ""}
      ${a.style === "transparent" ? field("Плотность оттенка", Math.round(a.opacity * 100) + "%", `<input type="range" min="0" max="1" step="0.05" value="${a.opacity}" data-set="appearance.opacity" data-num>`) : ""}
      ${field("Акцентный цвет", "Активная вкладка, выделение в поиске, переключатели", `<div class="swatches">${ACCENTS.map((c) => `<button class="swatch${c.toLowerCase() === a.accent.toLowerCase() ? " on" : ""}" style="background:${c}" data-accent="${c}" title="${c}"></button>`).join("")}<input type="color" value="${esc(a.accent)}" data-set="appearance.accent" title="Свой цвет"></div>`)}
      ${field("Цвет фона", "", `<input type="color" value="${esc(a.background)}" data-set="appearance.background">`)}
      ${field("Кнопки окна", "", seg(a.window_controls, [["mac", "Как в Mac"], ["windows", "Как в Windows"]], 'data-set="appearance.window_controls"'))}
      ${field("Ширина панели", "px", `<input type="number" min="160" max="480" value="${a.sidebar_width}" data-set="appearance.sidebar_width" data-num>`)}
      ${field("Отступ", "px — один для всего: края окна, между панелью и страницей, между блоками", `<input type="number" min="0" max="40" value="${a.content_margin}" data-set="appearance.content_margin" data-num>`)}
      ${field("Скругление", "px — страница; вкладки, плитки и кнопки чуть меньше", `<input type="number" min="0" max="30" value="${a.corner_radius}" data-set="appearance.corner_radius" data-num>`)}
      ${field("Схема сайтов", "", seg(a.site_theme, [["dark", "Тёмная"], ["light", "Светлая"], ["auto", "Как в системе"]], 'data-set="appearance.site_theme"'))}
      ${field("Шрифт интерфейса", "Пусто — системный", `<input type="text" value="${esc(a.font)}" data-set="appearance.font">`)}`;
    case "tabs": return `<h3>Вкладки</h3>
      ${field("Сохранять вкладки при закрытии", "Все вкладки, их порядок и активная вкладка восстанавливаются при запуске. Закреплённые сохраняются всегда.", sw(g.restore_session, 'data-toggle="general.restore_session"'))}
      ${field("Закрепление", "Правый клик по вкладке → «Закрепить сверху», Ctrl+D, или перетащите вкладку в плитки.", "")}`;
    case "search": return `<h3>Поиск</h3>
      ${field("Подсказки поисковика", "", sw(c.search.suggestions, 'data-toggle="search.suggestions"'))}
      <h4>Поисковики</h4>
      <div class="card">${engines().map((e, i) => field(`${e.name}  ·  ${e.keyword}`, esc(e.url),
        `${e.keyword === c.search.default ? '<span class="btn primary">По умолчанию</span>' : `<button class="btn" data-default="${esc(e.keyword)}">По умолчанию</button>`}
         <button class="icon" data-del-engine="${i}" title="Удалить">${svg("trash")}</button>`)).join("")}</div>
      <button class="btn" id="add-engine">${"Добавить поисковик"}</button>
      <p>В поиске (Ctrl+T) введите ключевое слово и пробел — например <kbd>y</kbd> <kbd>␣</kbd> — и запрос уйдёт сразу в этот поисковик. Можно и так: <kbd>@youtube</kbd>.</p>`;
    case "data": return `<h3>Данные</h3>
      ${field("Папка данных", `История, сессия, кэш, cookies и данные сайтов.<br><code>${esc(m.paths?.data || "")}</code>`,
        `<div class="btns"><button class="btn" data-cmd="pick_data_dir">Изменить…</button><button class="btn" data-open="data">Открыть</button></div>`)}
      ${field("Перезапуск", "Нужен после смены папки данных.", `<button class="btn" data-cmd="restart">Перезапустить</button>`)}
      ${field("Папка загрузок", g.downloads_dir ? `<code>${esc(g.downloads_dir)}</code>` : "Системная папка «Загрузки»",
        `<div class="btns"><button class="btn" data-cmd="pick_downloads_dir">Выбрать…</button><button class="btn" data-open="downloads">Открыть</button>${g.downloads_dir ? '<button class="btn" data-reset-downloads>Сбросить</button>' : ""}</div>`)}
      ${field("Спрашивать, куда сохранять", "При каждой загрузке откроется окно выбора места и имени файла", sw(g.ask_download, 'data-toggle="general.ask_download"'))}
      ${field("История", "", `<button class="btn danger" data-cmd="clear_history">Очистить</button>`)}
      ${field("Браузер по умолчанию", m.defaultBrowser ? "QBrowser зарегистрирован в Windows. Выберите его в «Приложения по умолчанию»." : "Регистрирует QBrowser в Windows (только для вашей учётной записи) и открывает выбор браузера.",
        m.defaultBrowser ? `<div class="btns"><button class="btn primary" data-default-browser="1">Открыть выбор</button><button class="btn" data-default-browser="0">Убрать</button></div>` : `<button class="btn primary" data-default-browser="1">Сделать по умолчанию</button>`)}`;
    case "mods": return `<h3>Моды</h3>
      <p>Моды меняют весь интерфейс: расположение, цвета, скрытие элементов, новые кнопки и команды, а также стили и скрипты сайтов. Положите папку мода в <code>${esc(m.paths?.mods || "mods")}</code>. Как писать свои — docs/MODS.md.</p>
      <div class="btns" style="margin-bottom:16px"><button class="btn" data-open="mods">Открыть папку модов</button><button class="btn" data-cmd="reload_config">Перезагрузить моды</button></div>
      ${(m.mods || []).map((md) => `<div class="card">
        ${field(`${md.name}${md.version ? "  " + md.version : ""}`, esc(md.description || "") + (md.author ? ` · ${esc(md.author)}` : ""), sw(md.enabled, `data-mod-toggle="${esc(md.id)}"`))}
        ${md.enabled ? (md.preferences || []).map((p) => modPrefField(md, p)).join("") : ""}
      </div>`).join("") || '<p>Модов пока нет.</p>'}`;
    case "extensions": {
      const pages = m.extensionPages || [];
      const rows = (m.extensions || []).map((x) => {
        const pg = pages.find((p) => p.folder === x.folder) || {};
        const btns = [pg.popup && `<button class="btn" data-ext="${esc(x.id)}" data-page="${esc(pg.popup)}">Меню</button>`,
                      pg.options && `<button class="btn" data-ext="${esc(x.id)}" data-page="${esc(pg.options)}">Настройки</button>`,
                      `<button class="icon" data-ext-remove="${esc(x.id)}" data-folder="${esc(x.folder)}" title="Удалить">${svg("trash")}</button>`].filter(Boolean).join("");
        return field(x.name, esc(x.folder), `<div class="btns">${btns}</div>`);
      }).join("");
      return `<h3>Расширения</h3>
      ${field("Расширения включены", "Расширения Chrome/Edge. Включение и выключение — после перезапуска.", sw(c.extensions.enabled, 'data-toggle="extensions.enabled"'))}
      <div class="btns" style="margin:16px 0">
        <button class="btn primary" data-install="file">Загрузить из файла (.crx / .zip)…</button>
        <button class="btn" data-install="folder">Загрузить папку…</button>
        <button class="btn" data-open="extensions">Открыть папку расширений</button>
      </div>
      <div class="card">${rows || field("Нет установленных расширений", "Скачайте .crx (например, через сайт-загрузчик из Chrome Web Store) или распакованную папку с manifest.json и нажмите «Загрузить».", "")}</div>
      <p>У WebView2 нет панели расширений: «Меню» и «Настройки» расширения открываются во вкладке. Папки в «extensions», начинающиеся с «_», пропускаются.</p>`;
    }
    case "perf": return `<h3>Производительность</h3>
      ${field("Заморозка фоновых вкладок", "секунд, 0 — никогда", `<input type="number" min="0" value="${pf.suspend_after_secs}" data-set="performance.suspend_after_secs" data-num>`)}
      ${field("Выгрузка фоновых вкладок из памяти", "секунд, 0 — никогда. Вкладки с музыкой не трогаются.", `<input type="number" min="0" value="${pf.unload_after_secs}" data-set="performance.unload_after_secs" data-num>`)}
      ${field("Размер истории", "записей", `<input type="number" min="100" value="${pf.max_history}" data-set="performance.max_history" data-num>`)}
      ${field("Инструменты разработчика (F12)", "", sw(pf.devtools, 'data-toggle="performance.devtools"'))}
      ${field("Аргументы движка", "Для опытных. После перезапуска.", `<input type="text" value="${esc(pf.extra_browser_args)}" data-set="performance.extra_browser_args">`)}`;
    case "keys": return `<h3>Горячие клавиши</h3>
      <p>Формат: Ctrl+Shift+Alt+Клавиша. Пусто — отключить.</p>
      <div class="card">${Object.entries(c.keys).map(([k, v]) => field(KEY_NAMES[k] || k, k, `<input type="text" value="${esc(v)}" data-set="keys.${esc(k)}">`)).join("")}</div>`;
    case "about": return `<h3>QBrowser ${esc(m.version || "")}</h3>
      ${field("Конфиг", `<code>${esc(m.paths?.config || "")}</code>`, `<div class="btns"><button class="btn" data-open="config">Открыть</button><button class="btn" data-cmd="reload_config">Перечитать</button></div>`)}
      ${field("Папка программы", `<code>${esc(m.paths?.app || "")}</code>`, "")}
      <p>Портативный браузер: всё хранится в папке программы и в папке данных. Движок — Microsoft WebView2.</p>`;
  }
  return "";
}

const KEY_NAMES = {
  new_tab: "Новая вкладка (поиск)", open_location: "Адресная строка", close_tab: "Закрыть вкладку", reopen_tab: "Вернуть закрытую",
  next_tab: "Следующая вкладка", prev_tab: "Предыдущая вкладка", pin_tab: "Закрепить", toggle_sidebar: "Свернуть панель",
  command_palette: "Команды", settings: "Настройки", devtools: "Инструменты разработчика", fullscreen: "Полный экран",
  reload: "Обновить", back: "Назад", forward: "Вперёд", tab_last: "Последняя вкладка",
};
for (let i = 1; i <= 8; i++) KEY_NAMES["tab_" + i] = `Вкладка ${i}`;

function modPrefField(md, p) {
  const v = md.values?.[p.key];
  const attrs = `data-mod-pref="${esc(md.id)}.${esc(p.key)}"`;
  let ctl;
  switch (p.type) {
    case "checkbox": ctl = sw(!!v, attrs); break;
    case "number": ctl = `<input type="number" value="${esc(v)}" ${attrs} data-num>`; break;
    case "color": ctl = `<input type="color" value="${esc(v)}" ${attrs}>`; break;
    case "select": ctl = `<select ${attrs}>${(p.options || []).map((o) => `<option ${o === v ? "selected" : ""}>${esc(o)}</option>`).join("")}</select>`; break;
    default: ctl = `<input type="text" value="${esc(v)}" ${attrs}>`;
  }
  return field(p.label || p.key, "", ctl);
}

$("#settings").addEventListener("click", (e) => {
  const t = e.target.closest("button, [data-v]"); if (!t) return;
  if (t.id === "s-close") return closeOverlay();
  if (t.dataset.page && !t.dataset.ext) { page = t.dataset.page; return renderSettings(); }
  const segEl = t.closest("[data-set]");
  if (t.dataset.v != null && segEl) { const [s, k] = segEl.dataset.set.split("."); return set(s, k, t.dataset.v); }
  if (t.dataset.toggle) { const [s, k] = t.dataset.toggle.split("."); return set(s, k, !t.classList.contains("on")); }
  if (t.dataset.modToggle) {
    const id = t.dataset.modToggle;
    const dis = new Set(S.config.mods.disabled);
    t.classList.contains("on") ? dis.add(id) : dis.delete(id);
    return set("mods", "disabled", [...dis]);
  }
  if (t.dataset.modPref) return set("mod_prefs", t.dataset.modPref, !t.classList.contains("on"));
  if (t.dataset.cmd) return send(t.dataset.cmd);
  if (t.dataset.open) return send("open_path", { what: t.dataset.open });
  if (t.dataset.default) return set("search", "default", t.dataset.default);
  if (t.dataset.delEngine) { const list = engines().filter((_, i) => i !== +t.dataset.delEngine); return send("engines", { engines: list }); }
  if (t.dataset.defaultBrowser) return send("default_browser", { on: t.dataset.defaultBrowser === "1" });
  if (t.dataset.ext) return send("open_extension", { id: t.dataset.ext, page: t.dataset.page });
  if (t.dataset.install) return send("install_extension", { from: t.dataset.install });
  if (t.dataset.extRemove) return send("remove_extension", { id: t.dataset.extRemove, folder: t.dataset.folder });
  if (t.id === "add-engine") return engineDialog();
  if (t.dataset.accent) return set("appearance", "accent", t.dataset.accent);
  if (t.dataset.resetDownloads != null) return set("general", "downloads_dir", "");
});
$("#settings").addEventListener("change", (e) => {
  const t = e.target;
  const coerce = (v) => (t.dataset.num != null ? Number(v) : v);
  if (t.dataset.set) { const i = t.dataset.set.indexOf("."); set(t.dataset.set.slice(0, i), t.dataset.set.slice(i + 1), coerce(t.value)); }
  if (t.dataset.modPref) set("mod_prefs", t.dataset.modPref, coerce(t.value));
});
$("#settings").addEventListener("keydown", (e) => { if (e.key !== "Escape") e.stopPropagation(); });

function engineDialog() {
  $("#dialog")?.remove();
  $("#overlay").insertAdjacentHTML("beforeend", `
    <div id="dialog" class="panel">
      <header>Добавить поисковик<button class="icon" data-x>${svg("x")}</button></header>
      <label>Название</label><input type="text" id="e-name">
      <label>Адрес поиска, %s вместо запроса</label><input type="text" id="e-url" placeholder="https://example.com/search?q=%s">
      <label>Адрес подсказок, %s вместо запроса (необязательно)</label><input type="text" id="e-suggest">
      <label>Ключевое слово</label><input type="text" id="e-key" placeholder="например: y">
      <div class="actions"><button class="btn" data-x>Отмена</button><button class="btn primary" id="e-save">Добавить</button></div>
    </div>`);
  const d = $("#dialog");
  d.addEventListener("keydown", (e) => { if (e.key !== "Escape") e.stopPropagation(); });
  $("#e-name").focus();
  d.onclick = (e) => {
    if (e.target.closest("[data-x]")) return d.remove();
    if (e.target.id !== "e-save") return;
    const eng = { name: $("#e-name").value.trim(), url: $("#e-url").value.trim(), suggest: $("#e-suggest").value.trim(), keyword: $("#e-key").value.trim() };
    if (!eng.name || !eng.url.includes("%s") || !eng.keyword) return toast("Заполните название, адрес с %s и ключевое слово");
    if (engines().some((x) => x.keyword === eng.keyword)) return toast("Такое ключевое слово уже есть");
    send("engines", { engines: [...engines(), eng] });
    d.remove();
  };
}

// ── Toast ────────────────────────────────────────────────────────────────
let toastTimer;
function toast(text) {
  const t = $("#toast");
  t.textContent = text;
  t.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove("show"), 3500);
}

// ── Public API for mods ──────────────────────────────────────────────────
window.QB = {
  recv,
  state: S,
  icons: ICONS,
  icon: svg,
  send,
  on(type, fn) { (listeners[type] ||= []).push(fn); },
  action(name) { send("action", { name }); },
  open(url, newTab = true) { send("open", { url, new_tab: newTab }); },
  toast,
  addCommand(cmd) { commands.push(cmd); },
  addButton({ id, title = "", icon = "globe", svg: raw, onClick, where = "bottombar" }) {
    const b = document.createElement("button");
    b.className = "icon"; if (id) b.id = id; b.title = title;
    b.innerHTML = raw || svg(icon);
    b.onclick = onClick;
    (where === "toolbar" ? $("#nav-buttons") : $("#mod-buttons")).appendChild(b);
    return b;
  },
  modPref(mod, key) { return S.meta?.mods?.find((m) => m.id === mod)?.values?.[key]; },
  openPalette, openSettings, closeOverlay, showMenu,
  setConfig: set,
  relayout: reportBounds,
};

fillIcons();
addEventListener("load", () => send("ready"));
