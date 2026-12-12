// Ember UI. Talks to the Rust core only through window.bridge.
"use strict";

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const B = window.bridge;
const call = (cmd, args) => B.call(cmd, args);

const state = {
  info: null, theme: null, themes: [], sensors: null, mode: "balanced",
  history: [], curves: null, fan: "cpu", draft: null, aura: null, zones: null, zone: "keyboard",
  tab: "wallpaper", ws: 1, canWrite: true, motion: 1, mood: "calm",
};

// ------------------------------------------------------------ helpers
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const debounce = (f, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => f(...a), ms); }; };
const toHex = ({ r, g, b }) => "#" + [r, g, b].map((x) => x.toString(16).padStart(2, "0")).join("");
const fromHex = (h) => ({ r: parseInt(h.slice(1, 3), 16), g: parseInt(h.slice(3, 5), 16), b: parseInt(h.slice(5, 7), 16) });
const cssVar = (n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const fmt = {
  temp: (v) => (v == null ? "–" : Math.round(v)),
  rpm: (v) => (v == null ? "–" : v === 0 ? "Off" : `${v.toLocaleString()} rpm`),
  pct: (v) => (v == null ? "–" : `${Math.round(v)}%`),
  // Compact forms for the small overview boxes.
  short: (v) => (v == null ? "–" : `${(v / 1000).toFixed(1)} GHz`),
  fan: (v) => (v == null ? "–" : v === 0 ? "Off" : v.toLocaleString()),
  mhz: (v) => (v == null ? "–" : v >= 1000 ? `${(v / 1000).toFixed(2)} GHz` : `${v} MHz`),
};
const title = (s) => s.charAt(0).toUpperCase() + s.slice(1).replace(/_/g, " ");

function toast(msg, kind = "") {
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = msg;
  $("#toasts").appendChild(el);
  setTimeout(() => { el.classList.add("out"); setTimeout(() => el.remove(), 320); }, kind === "error" ? 5200 : 2600);
}
async function attempt(p, okMsg) {
  try { const r = await p; if (okMsg) toast(okMsg); return r; }
  catch (e) { toast(String(e?.message || e), "error"); throw e; }
}

// Animated number: counts toward the new value unless number tweening is off.
const tweens = new WeakMap();
function tween(el, to, render) {
  if (to == null || Number.isNaN(to)) { el.textContent = "–"; el._v = null; return; }
  const from = el._v ?? to;
  el._v = to;
  if (!state.motion || cssVar("--ember-number-tween") === "0" || from === to) { el.textContent = render(to); return; }
  cancelAnimationFrame(tweens.get(el));
  const t0 = performance.now(), d = 650;
  const step = (now) => {
    const k = Math.min(1, (now - t0) / d), e = 1 - Math.pow(1 - k, 3);
    el.textContent = render(from + (to - from) * e);
    if (k < 1) tweens.set(el, requestAnimationFrame(step));
  };
  tweens.set(el, requestAnimationFrame(step));
}

function setFill(input) {
  const p = ((input.value - input.min) / (input.max - input.min)) * 100;
  input.style.setProperty("--fill", `${p}%`);
}

// Segmented controls: slide the pill under the selected button.
function syncSegmented(root, value, attr) {
  const btns = $$("button", root);
  let sel = null;
  btns.forEach((b) => {
    const on = b.dataset[attr] === value;
    b.setAttribute(b.getAttribute("role") === "tab" ? "aria-selected" : "aria-checked", on);
    if (on) sel = b;
  });
  const pill = $(".pill", root);
  if (sel && pill) {
    pill.style.width = `${sel.offsetWidth}px`;
    pill.style.transform = `translateX(${sel.offsetLeft}px)`;
  }
}

// ------------------------------------------------------------ workspaces
const WS_KEYS = { 1: "overview", 2: "performance", 3: "lighting", 4: "themes", 5: "settings" };
function goto(n) {
  n = clamp(+n, 1, 5);
  if (n === state.ws) return;
  const dir = n > state.ws ? 1 : -1;
  const prev = $(`.ws[data-ws="${state.ws}"]`), next = $(`.ws[data-ws="${n}"]`);
  document.documentElement.style.setProperty("--dir", dir);
  next.style.setProperty("--dir", dir);
  prev.style.setProperty("--dir", dir);
  next.classList.remove("leaving");
  prev.classList.add("leaving");
  prev.classList.remove("active");
  void next.offsetWidth;
  next.classList.add("active");
  setTimeout(() => prev.classList.remove("leaving"), 500);
  state.ws = n;
  document.body.dataset.ws = n;
  $$(".ws-btn").forEach((b) => b.classList.toggle("active", +b.dataset.ws === n));
  requestAnimationFrame(() => refreshSegments());
  if (n === 2) loadCurves();
  if (n === 3) startLightPreview(); else stopLightPreview();
  if (n === 4) renderThemesPage();
}
function refreshSegments() {
  syncSegmented($("#mode-switch"), state.mode, "mode");
  syncSegmented($("#mode-switch-2"), state.mode, "mode");
  syncSegmented($("#fan-pick"), state.fan, "fan");
  if (state.aura) syncSegmented($("#aura-speed"), state.aura.speed, "speed");
}

// ------------------------------------------------------------ theme
function applyTheme(p) {
  state.theme = p;
  const t = p.theme;
  $("#theme-vars").textContent = `:root {\n${p.css}}`;
  const b = document.body.dataset;
  b.appearance = t.meta.appearance;
  b.density = t.typography.density;
  b.cardStyle = t.shape.card_style;
  b.shadow = t.shape.shadow_depth;
  b.labels = t.layout.rail_collapsed ? "active" : "all";
  b.cols = t.layout.overview_columns;
  b.graphs = t.layout.show_graphs ? 1 : 0;
  b.pageTransitions = t.motion.page_transitions ? 1 : 0;
  b.hoverMicro = t.motion.hover_micro ? 1 : 0;
  b.reduced = t.motion.speed <= 0 ? 1 : 0;
  state.motion = t.motion.speed > 0 ? 1 : 0;
  setWallpaper(p.wallpaper, t);
  const n = $("#notice");
  n.hidden = !p.notice;
  n.textContent = p.notice || "";
  refreshSegments();
  drawGraph();
  if (state.curves) drawCurve();
  embers.recolor();
}

let wallTimer;
function setWallpaper(w, t) {
  const art = $(".backdrop .art");
  const url = w ? B.fileUrl(w.path) : null;
  const key = url || "none";
  const dim = w ? w.overlay_dim : t.wallpaper.overlay_dim;
  document.documentElement.style.setProperty("--wall-dim", dim);
  art.style.filter = "";
  art.style.setProperty("--art-blur", `${t.wallpaper.backdrop_blur_px / 32}px`);
  state.mood = w ? w.mood : "calm";
  document.body.dataset.mood = state.mood;
  $("#wall-name").textContent = w ? title(w.id.replace(/-/g, " ")) : "No wallpaper yet";
  $("#wall-mood").textContent = w ? `${title(w.mood)} mood` : "Drop images on the window or use the Themes page";
  if (art.dataset.key === key) return;
  const swap = () => {
    art.dataset.key = key;
    if (url) { art.style.setProperty("--wall", `url("${url}")`); art.classList.add("has-image"); }
    else { art.style.removeProperty("--wall"); art.classList.remove("has-image"); }
    art.classList.remove("swap");
  };
  if (!art.dataset.key || !state.motion) return swap();
  art.classList.add("swap");
  if (url) { const img = new Image(); img.onload = () => setTimeout(swap, 280); img.onerror = swap; img.src = url; }
  else setTimeout(swap, 280);
  clearInterval(wallTimer);
  if (t.wallpaper.mode === "cycle" && state.theme?.wallpapers.length > 1) {
    wallTimer = setInterval(nextWallpaper, t.wallpaper.cycle_minutes * 60000);
  }
}
async function nextWallpaper() {
  const ws = state.theme.wallpapers; if (ws.length < 2) return;
  const i = ws.findIndex((w) => w.id === state.theme.wallpaper?.id);
  applyTheme(await call("set_wallpaper", { id: ws[(i + 1) % ws.length].id }));
}

const sendPatch = debounce(async (patch) => {
  try { applyTheme(await call("update_theme", { patch })); renderIssues(); renderGallery(); }
  catch (e) { toast(String(e), "error"); }
}, 90);
// Merge nested patches made in quick succession so none are lost to the debounce.
let pending = {};
function patchTheme(path, value) {
  const keys = path.split(".");
  let o = pending;
  keys.slice(0, -1).forEach((k) => (o = o[k] = o[k] || {}));
  o[keys.at(-1)] = value;
  const p = pending;
  sendPatchNow(p);
}
const sendPatchNow = debounce((p) => { pending = {}; sendPatch(p); }, 30);

// ------------------------------------------------------------ sensors
function onSensors(s) {
  state.sensors = s;
  const cpuT = s.cpu_temp_c, gpuT = s.gpu_temp_c;
  gauge("#gauge-cpu", cpuT); gauge("#gauge-gpu", gpuT);
  tween($("#cpu-temp"), cpuT, (v) => Math.round(v));
  tween($("#gpu-temp"), gpuT, (v) => Math.round(v));
  $("#cpu-load").textContent = fmt.pct(s.cpu_usage_pct);
  $("#cpu-freq").textContent = fmt.short(s.cpu_freq_mhz);
  $("#cpu-fan").textContent = fmt.fan(s.cpu_fan_rpm);
  $("#gpu-load").textContent = fmt.pct(s.gpu_usage_pct);
  $("#gpu-clock").textContent = fmt.short(s.gpu_clock_mhz);
  $("#gpu-fan").textContent = fmt.fan(s.gpu_fan_rpm);
  $("#bar-cpu").textContent = cpuT == null ? "–" : `${Math.round(cpuT)}°`;
  $("#bar-gpu").textContent = gpuT == null ? "–" : `${Math.round(gpuT)}°`;
  $("#p-cpu").textContent = cpuT == null ? "–" : `${Math.round(cpuT)} °C`;
  $("#p-gpu").textContent = gpuT == null ? "–" : `${Math.round(gpuT)} °C`;
  $("#p-cpufan").textContent = fmt.rpm(s.cpu_fan_rpm);
  $("#p-gpufan").textContent = fmt.rpm(s.gpu_fan_rpm);
  $("#p-gpuw").textContent = s.gpu_power_w == null ? "–" : `${Math.round(s.gpu_power_w)} W`;
  const ram = s.ram_total_gb ? s.ram_used_gb / s.ram_total_gb : 0;
  $("#ram-text").textContent = `${s.ram_used_gb.toFixed(1)} / ${s.ram_total_gb.toFixed(1)} GB`;
  $("#ram-bar").style.width = `${ram * 100}%`;
  const disk = s.disk_total_gb ? s.disk_used_gb / s.disk_total_gb : 0;
  $("#disk-text").textContent = `${Math.round(s.disk_used_gb)} / ${Math.round(s.disk_total_gb)} GB`;
  $("#disk-bar").style.width = `${disk * 100}%`;
  state.history.push([cpuT, gpuT]);
  if (state.history.length > 120) state.history.shift();
  drawGraph();
  if (state.ws === 2 && state.curves) drawNow();
}
function gauge(sel, t) {
  const g = $(sel);
  const frac = t == null ? 0 : clamp((t - 20) / 80, 0, 1);
  $(".arc", g).style.strokeDasharray = `${frac * 235.6} 314.2`;
  g.classList.toggle("warm", t >= 80 && t < 90);
  g.classList.toggle("hot", t >= 90);
}

function drawGraph() {
  const c = $("#temp-graph");
  if (!c || !c.offsetWidth) return;
  const dpr = window.devicePixelRatio || 1;
  const w = c.offsetWidth, h = c.offsetHeight;
  if (c.width !== w * dpr) { c.width = w * dpr; c.height = h * dpr; }
  const x = c.getContext("2d");
  x.setTransform(dpr, 0, 0, dpr, 0, 0);
  x.clearRect(0, 0, w, h);
  const lo = 30, hi = 100, n = 120;
  const Y = (t) => h - 6 - ((clamp(t, lo, hi) - lo) / (hi - lo)) * (h - 14);
  x.strokeStyle = `rgb(${cssVar("--ember-surface2-rgb")} / .35)`;
  x.lineWidth = 1;
  x.font = `10px ${cssVar("--ember-font-mono") || "monospace"}`;
  x.fillStyle = cssVar("--ember-subtext0");
  for (const t of [40, 60, 80]) { x.beginPath(); x.moveTo(28, Y(t)); x.lineTo(w, Y(t)); x.stroke(); x.fillText(`${t}°`, 0, Y(t) + 3); }
  const series = [[0, "--ember-accent"], [1, "--ember-accent2"]];
  for (const [i, v] of series) {
    const pts = state.history.map((d, k) => [28 + ((k + n - state.history.length) / (n - 1)) * (w - 30), d[i]]).filter((p) => p[1] != null);
    if (pts.length < 2) continue;
    const col = cssVar(v), rgb = cssVar(v + "-rgb");
    x.beginPath();
    pts.forEach(([px, t], k) => {
      if (!k) return x.moveTo(px, Y(t));
      const [qx, qt] = pts[k - 1], mx = (qx + px) / 2;
      x.bezierCurveTo(mx, Y(qt), mx, Y(t), px, Y(t));
    });
    x.strokeStyle = col; x.lineWidth = 2; x.shadowColor = col; x.shadowBlur = 8; x.stroke(); x.shadowBlur = 0;
    x.lineTo(pts.at(-1)[0], h); x.lineTo(pts[0][0], h); x.closePath();
    const gr = x.createLinearGradient(0, 0, 0, h);
    gr.addColorStop(0, `rgb(${rgb} / .22)`); gr.addColorStop(1, `rgb(${rgb} / 0)`);
    x.fillStyle = gr; x.fill();
  }
}

// ------------------------------------------------------------ modes
const MODE_HINT = { silent: "Quiet fans, cooler chassis.", balanced: "Everyday performance.", turbo: "Full power for games and renders." };
async function setMode(m) {
  if (m === state.mode) return;
  try {
    await call("set_mode", { mode: m });
    onMode(m);
  } catch (e) { toast(String(e), "error"); }
}
function onMode(m) {
  state.mode = m;
  $("#bar-mode").textContent = title(m);
  $("#mode-hint").textContent = MODE_HINT[m];
  refreshSegments();
  if (state.ws === 2) loadCurves();
}

// ------------------------------------------------------------ fan curve editor
const CX = (t) => 50 + ((t - 20) / 90) * 570;
const CY = (d) => 262 - (d / 100) * 240;
const IX = (x) => 20 + ((x - 50) / 570) * 90;
const IY = (y) => ((262 - y) / 240) * 100;

async function loadCurves() {
  state.curves = await call("get_curves");
  state.draft = JSON.parse(JSON.stringify(state.curves[state.fan]));
  $("#s-floor").textContent = `${state.curves.safety_from_c} °C`;
  $("#s-limit").textContent = `${state.curves.hard_limit_c} °C`;
  drawCurve();
}
function drawCurve() {
  const svg = $("#curve"), c = state.curves;
  if (!c || !state.draft) return;
  const ns = "http://www.w3.org/2000/svg";
  const factory = c[`factory_${state.fan}`].points;
  const pts = state.draft.points;
  const path = (p) => p.map((q, i) => `${i ? "L" : "M"}${CX(q.temp_c)},${CY(q.duty)}`).join(" ");
  const grid = [];
  for (let t = 20; t <= 110; t += 10) grid.push(`<line x1="${CX(t)}" y1="22" x2="${CX(t)}" y2="262"/>`);
  for (let d = 0; d <= 100; d += 25) grid.push(`<line x1="50" y1="${CY(d)}" x2="620" y2="${CY(d)}"/>`);
  const ax = [];
  for (let t = 20; t <= 110; t += 10) ax.push(`<text x="${CX(t)}" y="282" text-anchor="middle">${t}°</text>`);
  for (let d = 0; d <= 100; d += 25) ax.push(`<text x="40" y="${CY(d) + 4}" text-anchor="end">${d}%</text>`);
  svg.innerHTML = `
    <defs><linearGradient id="curve-fill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="var(--ember-accent)" stop-opacity=".28"/><stop offset="1" stop-color="var(--ember-accent)" stop-opacity="0"/></linearGradient></defs>
    <rect class="safety" x="${CX(c.safety_from_c)}" y="22" width="${620 - CX(c.safety_from_c)}" height="240" rx="6"/>
    <text class="safety-label" x="${CX(c.safety_from_c) + 6}" y="36">safety floor</text>
    <g class="grid">${grid.join("")}</g>
    <g class="axis">${ax.join("")}</g>
    <line class="limit" x1="${CX(c.hard_limit_c)}" y1="22" x2="${CX(c.hard_limit_c)}" y2="262"/>
    <text class="limit-label" x="${CX(c.hard_limit_c) + 5}" y="52">limit</text>
    <path class="factory" d="${path(factory)}"/>
    <path class="area" d="${path(pts)} L${CX(pts[7].temp_c)},262 L${CX(pts[0].temp_c)},262 Z"/>
    <path class="line" d="${path(pts)}"/>
    <g id="now-g"></g>
    <g id="pts"></g>
    <text class="tip" id="curve-tip" x="0" y="0"></text>`;
  const g = $("#pts", svg);
  pts.forEach((p, i) => {
    const el = document.createElementNS(ns, "circle");
    el.setAttribute("class", "pt"); el.setAttribute("r", 7);
    el.setAttribute("cx", CX(p.temp_c)); el.setAttribute("cy", CY(p.duty));
    el.setAttribute("tabindex", 0);
    el.setAttribute("aria-label", `Point ${i + 1}: ${p.temp_c} degrees, ${p.duty} percent`);
    el.addEventListener("pointerdown", (e) => startDrag(e, i, el));
    el.addEventListener("keydown", (e) => nudgePoint(e, i));
    g.appendChild(el);
  });
  drawNow();
  const write = state.canWrite;
  $("#curve-apply").disabled = !write;
  $("#curve-reset").disabled = !write;
}
function drawNow() {
  const g = $("#now-g"); if (!g || !state.sensors || !state.draft) return;
  const t = state.fan === "cpu" ? state.sensors.cpu_temp_c : state.sensors.gpu_temp_c;
  if (t == null) { g.innerHTML = ""; return; }
  const p = state.draft.points;
  let d = p[0].duty;
  for (let i = 1; i < 8; i++) if (t <= p[i].temp_c) { d = p[i - 1].duty + (t - p[i - 1].temp_c) / (p[i].temp_c - p[i - 1].temp_c) * (p[i].duty - p[i - 1].duty); break; } else d = p[7].duty;
  const x = CX(clamp(t, 20, 110)), y = CY(d);
  g.innerHTML = `<line class="now" x1="${x}" y1="262" x2="${x}" y2="${y}"/><circle class="now-dot" cx="${x}" cy="${y}" r="5"/>`;
}
function svgPoint(e) {
  const svg = $("#curve"), r = svg.getBoundingClientRect();
  return { x: ((e.clientX - r.left) / r.width) * 640, y: ((e.clientY - r.top) / r.height) * 300 };
}
function movePoint(i, temp, duty) {
  const p = state.draft.points;
  const lo = i ? p[i - 1].temp_c + 1 : 20, hi = i < 7 ? p[i + 1].temp_c - 1 : 110;
  p[i].temp_c = Math.round(clamp(temp, lo, hi));
  p[i].duty = Math.round(clamp(duty, 0, 100));
}
function startDrag(e, i, el) {
  if (!state.canWrite) return;
  e.preventDefault();
  el.setPointerCapture(e.pointerId);
  el.classList.add("drag");
  const tip = $("#curve-tip");
  const move = (ev) => {
    const q = svgPoint(ev);
    movePoint(i, IX(q.x), IY(q.y));
    const p = state.draft.points[i];
    drawCurveFast();
    tip.setAttribute("x", CX(p.temp_c) + 12); tip.setAttribute("y", CY(p.duty) - 12);
    tip.textContent = `${p.temp_c}° · ${p.duty}%`;
  };
  const up = () => { el.classList.remove("drag"); tip.textContent = ""; el.removeEventListener("pointermove", move); el.removeEventListener("pointerup", up); drawCurve(); };
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", up);
}
function drawCurveFast() {
  const pts = state.draft.points;
  const path = pts.map((q, i) => `${i ? "L" : "M"}${CX(q.temp_c)},${CY(q.duty)}`).join(" ");
  $("#curve .line").setAttribute("d", path);
  $("#curve .area").setAttribute("d", `${path} L${CX(pts[7].temp_c)},262 L${CX(pts[0].temp_c)},262 Z`);
  $$("#curve .pt").forEach((el, i) => { el.setAttribute("cx", CX(pts[i].temp_c)); el.setAttribute("cy", CY(pts[i].duty)); });
  drawNow();
}
function nudgePoint(e, i) {
  const p = state.draft.points[i];
  const step = e.shiftKey ? 5 : 1;
  const map = { ArrowUp: [0, step], ArrowDown: [0, -step], ArrowLeft: [-step, 0], ArrowRight: [step, 0] };
  if (!map[e.key] || !state.canWrite) return;
  e.preventDefault();
  movePoint(i, p.temp_c + map[e.key][0], p.duty + map[e.key][1]);
  drawCurveFast();
}
async function applyCurve() {
  // Keep duties rising before sending; the core validates again.
  const p = state.draft.points;
  for (let i = 1; i < 8; i++) if (p[i].duty < p[i - 1].duty) p[i].duty = p[i - 1].duty;
  try {
    const r = await call("set_curve", { fan: state.fan, points: p });
    state.draft = JSON.parse(JSON.stringify(r.applied));
    state.curves[state.fan] = JSON.parse(JSON.stringify(r.applied));
    drawCurve();
    $("#curve-safety").textContent = r.raised_for_safety ? "Some hot points were raised to the factory minimum." : "";
    toast(`${state.fan.toUpperCase()} fan curve applied`);
  } catch (e) { toast(String(e), "error"); }
}

// ------------------------------------------------------------ lighting
const EFFECTS = {
  static: ["Static", '<circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2.5"/>'],
  breathe: ["Breathing", '<path d="M2 12h4l2-5 4 10 3-7 2 2h5"/>'],
  color_cycle: ["Colour cycle", '<path d="M20 12a8 8 0 1 1-3-6.2"/><path d="M20 4v4h-4"/>'],
  rainbow: ["Rainbow", '<path d="M3 17a9 9 0 0 1 18 0"/><path d="M7 17a5 5 0 0 1 10 0"/>'],
  star: ["Starry night", '<path d="m12 4 1.8 4.6L18 10l-4.2 1.4L12 16l-1.8-4.6L6 10l4.2-1.4z"/><circle cx="19" cy="18" r="1"/><circle cx="5" cy="18" r="1"/>'],
  rain: ["Rain", '<path d="M7 4v5M12 8v6M17 5v5M9 14v6M15 15v5"/>'],
  highlight: ["Highlight", '<rect x="4" y="7" width="16" height="10" rx="2"/><path d="M8 11h2"/>'],
  laser: ["Laser", '<path d="M3 12h18M14 7l5 5-5 5"/>'],
  ripple: ["Ripple", '<circle cx="12" cy="12" r="2"/><circle cx="12" cy="12" r="5.5"/><circle cx="12" cy="12" r="9"/>'],
  strobe: ["Strobing", '<path d="M13 3 6 13h5l-1 8 7-11h-5z"/>'],
  comet: ["Comet", '<circle cx="17" cy="7" r="3"/><path d="M14.5 9.5 4 20M12 7 5 14M17 12l-6 6"/>'],
  flash: ["Flash & dash", '<path d="M4 8h9M4 12h13M4 16h7"/>'],
};
const ZONES = { keyboard: "Keyboard", logo: "Logo", lightbar: "Lightbar", lid: "Lid", rear: "Rear light" };

function buildLaptop() {
  const svg = $("#laptop");
  const rows = [14, 14, 14, 13, 12, 9];
  let keys = "";
  const kx0 = 92, ky0 = 228, kw = 376, kh = 118;
  rows.forEach((n, r) => {
    const w = kw / n;
    for (let i = 0; i < n; i++) {
      const wide = r === 5 && i === 4 ? 3 : 1;
      if (r === 5 && i > 4 && i < 7) continue;
      keys += `<rect class="key" data-c="${i / n}" data-r="${r}" x="${kx0 + i * w + 2}" y="${ky0 + r * (kh / 6) + 2}" width="${w * wide - 4}" height="${kh / 6 - 4}" rx="3"/>`;
    }
  });
  svg.innerHTML = `
    <defs><filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6"/></filter></defs>
    <g class="zone" data-zone="rear"><rect class="hit" x="70" y="2" width="420" height="22" rx="8"/>
      <rect class="glow" x="110" y="10" width="340" height="6" rx="3" filter="url(#soft)"/><rect class="glow core" x="110" y="11" width="340" height="4" rx="2"/></g>
    <rect class="screen" x="80" y="26" width="400" height="168" rx="12"/>
    <g class="zone" data-zone="lid"><rect class="hit" x="86" y="32" width="388" height="156" rx="9"/>
      <rect class="glow" x="96" y="40" width="368" height="3" rx="1.5" opacity=".7"/><rect class="glow" x="96" y="177" width="368" height="3" rx="1.5" opacity=".7"/>
      <text class="label" x="280" y="118" text-anchor="middle">Lid lights</text></g>
    <g class="zone" data-zone="logo"><rect class="hit" x="252" y="58" width="56" height="44" rx="10"/>
      <path class="glow" d="M266 92 280 66l14 26-14-7z" filter="url(#soft)"/><path class="glow core" d="M266 92 280 66l14 26-14-7z"/></g>
    <path class="body" d="M60 204h440l18 168a14 14 0 0 1-14 16H56a14 14 0 0 1-14-16z"/>
    <g class="zone" data-zone="keyboard"><rect class="hit" x="86" y="222" width="388" height="130" rx="10"/><g id="keys">${keys}</g></g>
    <rect x="232" y="356" width="96" height="22" rx="5" fill="none" stroke="rgb(var(--ember-surface2-rgb))"/>
    <g class="zone" data-zone="lightbar"><rect class="hit" x="40" y="386" width="480" height="28" rx="10"/>
      <rect class="glow" x="56" y="394" width="448" height="8" rx="4" filter="url(#soft)"/><rect class="glow core" x="56" y="395" width="448" height="5" rx="2.5"/></g>`;
  $$(".zone", svg).forEach((z) => z.addEventListener("click", () => { state.zone = z.dataset.zone; renderZonePanel(); }));
  $$(".key", svg).forEach((k) => k.addEventListener("pointerenter", () => (k._hit = performance.now())));
}

function renderZonePanel() {
  $$("#laptop .zone").forEach((z) => {
    z.classList.toggle("selected", z.dataset.zone === state.zone);
    z.classList.toggle("off", !state.zones[z.dataset.zone].awake);
  });
  const zp = state.zones[state.zone];
  $("#zone-panel").innerHTML = `<b>${ZONES[state.zone]}</b>` +
    [["awake", "While on"], ["sleep", "While asleep"], ["boot", "At start-up"], ["shutdown", "At shutdown"]]
      .map(([k, l]) => `<label><input type="checkbox" data-k="${k}" ${zp[k] ? "checked" : ""} ${state.canWrite ? "" : "disabled"}>${l}</label>`).join("");
  $$("#zone-panel input").forEach((i) => i.addEventListener("change", async () => {
    state.zones[state.zone][i.dataset.k] = i.checked;
    renderZonePanel();
    try { await call("set_power_zones", { zones: state.zones }); } catch (e) { toast(String(e), "error"); }
  }));
}

function renderEffects() {
  $("#effects").innerHTML = Object.entries(EFFECTS).map(([k, [name, icon]]) =>
    `<button class="effect" role="radio" data-effect="${k}" aria-checked="${state.aura.effect === k}"><svg viewBox="0 0 24 24">${icon}</svg>${name}</button>`).join("");
  $$("#effects .effect").forEach((b) => b.addEventListener("click", () => { state.aura.effect = b.dataset.effect; syncAuraUI(); pushAura(); }));
}
function syncAuraUI() {
  const a = state.aura;
  $$("#effects .effect").forEach((b) => b.setAttribute("aria-checked", b.dataset.effect === a.effect));
  $("#aura-color").value = toHex(a.color);
  $("#aura-color2").value = toHex(a.color2);
  $("#color2-field").hidden = a.effect !== "breathe";
  $("#aura-brightness").value = a.brightness; setFill($("#aura-brightness"));
  $("#aura-bright-val").textContent = a.brightness;
  $("#quick-brightness").value = a.brightness; setFill($("#quick-brightness"));
  $("#quick-effect").textContent = EFFECTS[a.effect][0];
  $("#quick-bright").textContent = a.brightness ? `Brightness ${a.brightness} of 3` : "Backlight off";
  $("#quick-swatch").style.background = ["rainbow", "color_cycle"].includes(a.effect)
    ? "conic-gradient(#f38ba8,#fab387,#f9e2af,#a6e3a1,#89b4fa,#cba6f7,#f38ba8)" : toHex(a.color);
  $("#quick-swatch").style.color = toHex(a.color);
  $("#effect-note").textContent = ["highlight", "laser", "ripple"].includes(a.effect) ? "Reacts to key presses" : "";
  syncSegmented($("#aura-speed"), a.speed, "speed");
}
const pushAura = debounce(async () => {
  try { await call("set_aura", { aura: state.aura }); } catch (e) { toast(String(e), "error"); }
}, 150);

// Live preview of the chosen effect on the drawing.
let lightRaf = 0, drops = [];
const hsl = (h, s = 80, l = 68) => `hsl(${h % 360} ${s}% ${l}%)`;
function startLightPreview() { if (!lightRaf) lightRaf = requestAnimationFrame(lightFrame); }
function stopLightPreview() { cancelAnimationFrame(lightRaf); lightRaf = 0; }
function lightFrame(now) {
  lightRaf = requestAnimationFrame(lightFrame);
  const a = state.aura; if (!a) return;
  const sp = { slow: 0.5, normal: 1, fast: 2 }[a.speed] * (state.motion ? 1 : 0);
  const t = (now / 1000) * sp;
  const c1 = toHex(a.color), c2 = toHex(a.color2);
  const bright = a.brightness / 3;
  const keys = $$("#laptop .key");
  const keyColor = (k) => {
    const c = +k.dataset.c, r = +k.dataset.r;
    switch (a.effect) {
      case "breathe": { const s = (Math.sin(t * 2) + 1) / 2; return [Math.sin(t) > 0 ? c1 : c2, 0.15 + 0.85 * s]; }
      case "color_cycle": return [hsl(t * 60), 1];
      case "rainbow": return [hsl(c * 300 - t * 120 + r * 12), 1];
      case "strobe": return [c1, Math.sin(t * 12) > 0 ? 1 : 0.06];
      case "star": { const s = Math.sin(c * 97 + r * 13 + t * 2.3); return [c1, s > 0.82 ? 1 : 0.12]; }
      case "rain": { const y = (t * 1.6 + c * 7.3) % 1.6; return [c1, Math.abs(r / 5 - y) < 0.2 ? 1 : 0.1]; }
      case "comet": { const x = (t * 0.6) % 1.4 - 0.2; const d = x - c; return [c1, d >= 0 && d < 0.25 ? 1 - d * 3.5 : 0.08]; }
      case "flash": { const x = (t * 0.9) % 1.3 - 0.15; return [c1, Math.abs(x - c) < 0.08 ? 1 : 0.08]; }
      case "highlight": case "laser": case "ripple": {
        const age = k._hit ? (now - k._hit) / 700 : 9;
        return [c1, age < 1 ? 1 - age : 0.1];
      }
      default: return [c1, 1];
    }
  };
  keys.forEach((k) => { const [c, o] = keyColor(k); k.style.fill = c; k.style.opacity = (0.12 + 0.88 * o) * (0.25 + 0.75 * bright); });
  const zoneCol = a.effect === "rainbow" || a.effect === "color_cycle" ? hsl(t * 60) : a.effect === "breathe" && Math.sin(t) <= 0 ? c2 : c1;
  const zoneOp = a.effect === "breathe" ? 0.2 + 0.8 * (Math.sin(t * 2) + 1) / 2 : a.effect === "strobe" ? (Math.sin(t * 12) > 0 ? 1 : 0.1) : 1;
  $$("#laptop .glow").forEach((g) => {
    const off = !state.zones[g.closest(".zone").dataset.zone].awake;
    g.style.fill = zoneCol;
    g.style.opacity = off ? 0.06 : zoneOp * (0.3 + 0.7 * bright);
  });
}

const KIND_ICON = {
  laptop_keyboard: '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
  rear_light: '<path d="M4 12h16M7 8l-2-2M17 8l2-2M12 7V4"/>',
  mouse: '<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v3"/>',
  keyboard: '<rect x="2" y="6" width="20" height="12" rx="2"/><path d="M6 10h12M7 14h10"/>',
  headset: '<path d="M4 14v-2a8 8 0 0 1 16 0v2"/><rect x="3" y="14" width="4" height="6" rx="1.5"/><rect x="17" y="14" width="4" height="6" rx="1.5"/>',
  storage: '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 12h6M17 12h.01"/>',
  other: '<circle cx="12" cy="12" r="8"/>',
};
function renderDevices() {
  const list = state.info.device.lighting_devices;
  $("#devices").innerHTML = list.length ? list.map((d) => `
    <li><svg viewBox="0 0 24 24">${KIND_ICON[d.kind] || KIND_ICON.other}</svg>
      <div><b>${d.name}</b><span class="muted">${d.controllable ? "Follows the effect above" : "Ember can't control this device yet"}</span></div>
      <span class="badge ${d.controllable ? "ok" : "no"}">${d.controllable ? "Synced" : "Detected"}</span></li>`).join("")
    : `<li><div><b>No lighting devices found</b><span class="muted">Plug in a device, then reopen this page.</span></div></li>`;
}

// ------------------------------------------------------------ themes page
async function renderThemesPage() {
  state.themes = await call("list_themes");
  renderGallery();
  renderIssues();
  renderTab();
}
function renderGallery() {
  const active = state.theme?.id;
  const cards = state.themes.map((t) => {
    const [base, surf, text, acc, acc2] = t.swatch;
    return `<button class="theme-card" aria-pressed="${t.id === active}" data-id="${t.id}"
      style="--c-base:${base};--c-surface:${surf};--c-text:${text};--c-accent:${acc};--c-accent2:${acc2}">
      <div class="mock"><span class="rail"></span><span class="pane"><i></i><i></i><b></b></span></div>
      <span class="name">${t.name}${t.customized ? '<i class="tweaked" title="You tweaked this theme"></i>' : ""}<small>${t.appearance}</small></span></button>`;
  });
  cards.push(`<button class="theme-card auto" aria-pressed="${active === "auto"}" data-id="auto">
      <div class="mock">Colours picked from your wallpaper</div><span class="name">Auto from wallpaper</span></button>`);
  $("#gallery").innerHTML = cards.join("");
  $$("#gallery .theme-card").forEach((c) => c.addEventListener("click", () => pickTheme(c.dataset.id)));
  $("#custom-title").textContent = `Customize ${state.theme?.theme.meta.name || ""}`;
  $("#theme-reset").hidden = !state.theme?.customized;
}
async function pickTheme(id) {
  try {
    if (id === "auto") {
      const w = state.theme.wallpaper;
      if (!w) return toast("Pick or add a wallpaper first, then choose Auto.", "error");
      applyTheme(await call("set_auto_theme", { wallpaper: w.id }));
    } else applyTheme(await call("set_theme", { id }));
    renderGallery(); renderIssues(); renderTab();
  } catch (e) { toast(String(e), "error"); }
}
function renderIssues() {
  const box = $("#issues"), iss = state.theme?.issues || [];
  box.hidden = !iss.length;
  box.textContent = iss.length ? `Hard to read: ${iss.map((i) => `${i.fg} on ${i.bg} (${i.ratio.toFixed(1)}:1, needs ${i.min})`).join(", ")}` : "";
}

// Form builders bound to theme-file paths ("shape.radius_px" etc.).
const get = (path) => path.split(".").reduce((o, k) => o?.[k], state.theme.theme);
function slider(path, label, min, max, step, show = (v) => v) {
  const v = get(path) ?? min;
  return `<label class="field"><span>${label}</span><input type="range" data-path="${path}" min="${min}" max="${max}" step="${step}" value="${v}"><span class="val">${show(v)}</span></label>`;
}
function select(path, label, opts) {
  const v = get(path);
  return `<label class="field wide"><span>${label}</span><select data-path="${path}">${opts.map(([k, l]) => `<option value="${k}" ${k === v ? "selected" : ""}>${l}</option>`).join("")}</select></label>`;
}
function toggle(path, label, invert = false) {
  const v = invert ? !get(path) : !!get(path);
  return `<label class="switch-row"><span>${label}</span><input type="checkbox" role="switch" data-path="${path}" ${invert ? 'data-invert="1"' : ""} ${v ? "checked" : ""}></label>`;
}
const ROLE_LABEL = { base: "Background", mantle: "Panel", crust: "Deepest", surface0: "Card", surface1: "Card border", surface2: "Raised", overlay0: "Overlay 1", overlay1: "Overlay 2", overlay2: "Overlay 3", text: "Text", subtext0: "Muted text", subtext1: "Soft text", accent: "Accent", accent2: "Second accent", success: "Success", warning: "Warning", danger: "Danger" };
const FONTS_UI = [["Inter", "Inter"], ["Segoe UI", "Segoe UI"], ["JetBrains Mono", "JetBrains Mono"], ["system-ui", "System"], ["Noto Sans JP", "Noto Sans JP (if installed)"], ["Bahnschrift", "Bahnschrift"]];
const FONTS_MONO = [["JetBrains Mono", "JetBrains Mono"], ["Cascadia Code", "Cascadia Code"], ["Consolas", "Consolas"], ["Inter", "Inter"]];

function renderTab() {
  if (!state.theme) return;
  $$("#custom-tabs button").forEach((b) => b.setAttribute("aria-selected", b.dataset.tab === state.tab));
  const t = state.theme.theme;
  const pct = (v) => `${Math.round(v * 100)}%`;
  const px = (v) => `${v}px`;
  let html = "";
  switch (state.tab) {
    case "wallpaper": {
      const ws = state.theme.wallpapers, cur = state.theme.wallpaper?.id;
      html = ws.length
        ? `<div class="walls">${ws.map((w) => `<button class="wall" aria-pressed="${w.id === cur}" data-wall="${w.id}" style="background-image:url('${B.fileUrl(w.path)}')"><span>${title(w.id.replace(/-/g, " "))}</span></button>`).join("")}</div>`
        : `<div class="wall-empty">No wallpapers yet. Drop images anywhere on this window, or put them in the wallpaper folder.</div>`;
      html += `<div class="row-actions"><button class="ghost" id="open-walls">Open wallpaper folder</button>
        <button class="ghost" id="auto-from-wall" ${state.theme.wallpaper ? "" : "disabled"}>Make a theme from this wallpaper</button></div>
        ${select("wallpaper.mode", "Change wallpaper", [["fixed", "Never"], ["shuffle_on_launch", "Each time Ember opens"], ["cycle", "Every few minutes"]])}
        ${t.wallpaper.mode === "cycle" ? slider("wallpaper.cycle_minutes", "Every", 1, 120, 1, (v) => `${v} min`) : ""}
        ${slider("wallpaper.overlay_dim", "Dim wallpaper", 0, 0.9, 0.05, pct)}
        ${slider("wallpaper.backdrop_blur_px", "Soften wallpaper", 0, 96, 4, px)}
        ${slider("wallpaper.parallax", "Parallax", 0, 1, 0.05, pct)}`;
      break;
    }
    case "colors":
      html = `<div class="swatches">${["accent", "accent2"].map((r) => `<label class="swatch-field"><input type="color" data-role="${r}" value="${t.palette[r]}">${ROLE_LABEL[r]}</label>`).join("")}</div>
        <p class="sub-h">All colours</p>
        <div class="swatches">${Object.keys(ROLE_LABEL).filter((r) => !r.startsWith("accent")).map((r) => `<label class="swatch-field"><input type="color" data-role="${r}" value="${t.palette[r]}">${ROLE_LABEL[r]}</label>`).join("")}</div>`;
      break;
    case "type":
      html = select("typography.ui_font", "Interface font", FONTS_UI) + select("typography.mono_font", "Number font", FONTS_MONO) +
        slider("typography.scale_percent", "Size", 75, 150, 5, (v) => `${v}%`) +
        select("typography.density", "Spacing", [["compact", "Compact"], ["cozy", "Cozy"], ["comfortable", "Comfortable"]]) +
        slider("typography.heading_weight", "Heading weight", 300, 900, 100) + slider("typography.body_weight", "Body weight", 300, 700, 100) +
        slider("typography.numeric_letter_spacing_em", "Number spacing", -0.1, 0.2, 0.01, (v) => `${(+v).toFixed(2)}em`);
      break;
    case "shape":
      html = slider("shape.radius_px", "Corner radius", 0, 32, 1, px) +
        slider("shape.radius_card_px", "Tile corners", 0, 32, 1, px) + slider("shape.radius_button_px", "Button corners", 0, 32, 1, px) +
        slider("shape.card_opacity", "Tile opacity", 0.2, 1, 0.02, pct) + slider("shape.blur_px", "Glass blur", 0, 64, 2, px) +
        slider("shape.border_width_px", "Border", 0, 4, 1, px) + slider("shape.shadow_depth", "Shadow", 0, 3, 1) +
        select("shape.card_style", "Tile fill", [["flat", "Flat"], ["gradient", "Gradient"]]);
      break;
    case "motion":
      html = slider("motion.speed", "Animation speed", 0, 2, 0.1, (v) => (+v === 0 ? "Off" : `${(+v).toFixed(1)}×`)) +
        select("motion.easing", "Feel", [["spring", "Springy"], ["ease_out", "Smooth"], ["linear", "Linear"]]) +
        toggle("motion.page_transitions", "Workspace slide") + toggle("motion.number_tween", "Counting numbers") + toggle("motion.hover_micro", "Hover glow and lift");
      break;
    case "layout":
      html = toggle("layout.rail_collapsed", "Show all page names in the bar", true) +
        slider("layout.overview_columns", "Overview columns", 2, 4, 1) + toggle("layout.show_graphs", "Temperature graph");
      break;
  }
  const body = $("#custom-body");
  body.innerHTML = html;
  body.style.animation = "none"; void body.offsetWidth; body.style.animation = "";
  bindTab(body);
}
function bindTab(body) {
  $$("input[type=range][data-path]", body).forEach((i) => {
    setFill(i);
    const val = i.parentElement.querySelector(".val");
    const show = (v) => {
      const p = i.dataset.path;
      if (p.includes("opacity") || p.includes("overlay_dim") || p.includes("parallax")) return `${Math.round(v * 100)}%`;
      if (p.endsWith("_px")) return `${v}px`;
      if (p === "motion.speed") return +v === 0 ? "Off" : `${(+v).toFixed(1)}×`;
      if (p === "typography.scale_percent") return `${v}%`;
      if (p === "wallpaper.cycle_minutes") return `${v} min`;
      if (p.includes("letter_spacing")) return `${(+v).toFixed(2)}em`;
      return v;
    };
    i.addEventListener("input", () => { setFill(i); val.textContent = show(i.value); patchTheme(i.dataset.path, +i.value); });
  });
  $$("select[data-path]", body).forEach((s) => s.addEventListener("change", () => { patchTheme(s.dataset.path, s.value); if (s.dataset.path === "wallpaper.mode") setTimeout(renderTab, 200); }));
  $$("input[type=checkbox][data-path]", body).forEach((c) => c.addEventListener("change", () => patchTheme(c.dataset.path, c.dataset.invert ? !c.checked : c.checked)));
  $$("input[type=color][data-role]", body).forEach((c) => c.addEventListener("input", () => patchTheme(`palette.${c.dataset.role}`, c.value)));
  $$(".wall", body).forEach((w) => w.addEventListener("click", async () => {
    applyTheme(await call("set_wallpaper", { id: w.dataset.wall }));
    $$(".wall", body).forEach((x) => x.setAttribute("aria-pressed", x === w));
  }));
  $("#open-walls", body)?.addEventListener("click", () => attempt(call("open_wallpaper_folder")).catch(() => {}));
  $("#auto-from-wall", body)?.addEventListener("click", () => pickTheme("auto"));
}

// ------------------------------------------------------------ settings page
function renderSettings() {
  const d = state.info.device;
  const v = d.verified;
  $("#device-kv").innerHTML = [
    ["Model", d.product], ["Processor", d.cpu_name], ["Graphics", d.gpu_name || "Not detected"],
    ["Connection", d.backend === "simulated" ? "Simulated laptop" : "Laptop firmware + lighting controller"],
    ["Keyboard", v ? title(v.keyboard) : "Unknown"],
  ].map(([k, val]) => `<div><dt>${k}</dt><dd>${val}</dd></div>`).join("");
  const acc = $("#access-note");
  if (d.backend === "simulated") { acc.className = "access ok"; acc.textContent = "Demo mode: changes stay inside Ember."; }
  else if (v) { acc.className = "access ok"; acc.textContent = `${v.name} is verified. Modes, fan curves and lighting can be changed.`; }
  else { acc.className = "access ro"; acc.textContent = "This model hasn't been tested with Ember yet, so it only shows readings. Nothing is written to the hardware."; }
  $("#demo-toggle").checked = state.info.demo;
  $("#version").textContent = `Ember ${state.info.version}`;
  $("#cpu-name").textContent = shortName(d.cpu_name);
  $("#gpu-name").textContent = shortName(d.gpu_name || "");
}
const shortName = (n) => n.replace(/\(R\)|\(TM\)|Intel |NVIDIA |GeForce |AMD |CPU|@.*$/g, "").replace(/\s+/g, " ").trim();

function applyAccess() {
  state.canWrite = state.info.can_write;
  $$("#mode-switch, #mode-switch-2").forEach((s) => s.classList.toggle("locked", !state.canWrite));
  $$(".segmented button, .effect, #aura-color, #aura-color2, #aura-brightness, #quick-brightness, #aura-from-theme").forEach((b) => {
    if (b.closest("#fan-pick")) return;
    b.disabled = !state.canWrite;
  });
}

// ------------------------------------------------------------ ambient embers
const embers = (() => {
  const c = $("#embers"), x = c.getContext("2d");
  let parts = [], cols = [], last = 0, raf = 0;
  const N = 26;
  const resize = () => { const d = window.devicePixelRatio || 1; c.width = innerWidth * d; c.height = innerHeight * d; x.setTransform(d, 0, 0, d, 0, 0); };
  const spawn = (y) => ({ x: Math.random() * innerWidth, y: y ?? innerHeight + 10, r: 0.6 + Math.random() * 1.8, v: 0.2 + Math.random() * 0.5, ph: Math.random() * 6.28, c: cols[(Math.random() * cols.length) | 0], a: 0.25 + Math.random() * 0.45 });
  function recolor() { cols = ["--ember-accent", "--ember-accent2", "--ember-warning"].map(cssVar).filter(Boolean); parts.forEach((p) => (p.c = cols[(Math.random() * cols.length) | 0])); }
  function frame(now) {
    raf = requestAnimationFrame(frame);
    if (now - last < 33) return; // ~30 fps is plenty for ambience
    const dt = Math.min(3, (now - last) / 16.7); last = now;
    x.clearRect(0, 0, innerWidth, innerHeight);
    const sp = { calm: 0.7, bright: 1, intense: 1.8 }[state.mood] || 1;
    for (const p of parts) {
      p.y -= p.v * sp * dt; p.ph += 0.02 * sp * dt; p.x += Math.sin(p.ph) * 0.35 * sp;
      if (p.y < -10) Object.assign(p, spawn());
      const fade = Math.min(1, p.y / (innerHeight * 0.35));
      x.globalAlpha = p.a * fade; x.fillStyle = p.c; x.shadowColor = p.c; x.shadowBlur = 8;
      x.beginPath(); x.arc(p.x, p.y, p.r, 0, 6.283); x.fill();
    }
    x.globalAlpha = 1; x.shadowBlur = 0;
  }
  function run() {
    cancelAnimationFrame(raf);
    if (!state.motion || document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches) { x.clearRect(0, 0, innerWidth, innerHeight); return; }
    raf = requestAnimationFrame(frame);
  }
  resize(); recolor();
  parts = Array.from({ length: N }, () => spawn(Math.random() * innerHeight));
  addEventListener("resize", resize);
  document.addEventListener("visibilitychange", run);
  return { recolor: () => { recolor(); run(); }, run };
})();

// ------------------------------------------------------------ wiring
function wire() {
  $$(".ws-btn").forEach((b) => b.addEventListener("click", () => goto(b.dataset.ws)));
  $$("[data-goto]").forEach((b) => b.addEventListener("click", () => goto(b.dataset.goto)));
  $$("#mode-switch button, #mode-switch-2 button").forEach((b) => b.addEventListener("click", () => setMode(b.dataset.mode)));
  $$("#fan-pick button").forEach((b) => b.addEventListener("click", () => {
    state.fan = b.dataset.fan; syncSegmented($("#fan-pick"), state.fan, "fan");
    state.draft = JSON.parse(JSON.stringify(state.curves[state.fan])); $("#curve-safety").textContent = ""; drawCurve();
  }));
  $("#curve-apply").addEventListener("click", applyCurve);
  $("#curve-reset").addEventListener("click", async () => { try { await call("reset_curves"); await loadCurves(); toast("Factory fan curves restored"); } catch (e) { toast(String(e), "error"); } });

  $$("#aura-speed button").forEach((b) => b.addEventListener("click", () => { state.aura.speed = b.dataset.speed; syncAuraUI(); pushAura(); }));
  $("#aura-color").addEventListener("input", (e) => { state.aura.color = fromHex(e.target.value); syncAuraUI(); pushAura(); });
  $("#aura-color2").addEventListener("input", (e) => { state.aura.color2 = fromHex(e.target.value); syncAuraUI(); pushAura(); });
  for (const id of ["#aura-brightness", "#quick-brightness"]) {
    $(id).addEventListener("input", (e) => { state.aura.brightness = +e.target.value; syncAuraUI(); pushAura(); });
  }
  $("#aura-from-theme").addEventListener("click", () => {
    state.aura.color = fromHex(cssVar("--ember-accent")); state.aura.color2 = fromHex(cssVar("--ember-accent2"));
    syncAuraUI(); pushAura();
  });

  $$("#custom-tabs button").forEach((b) => b.addEventListener("click", () => { state.tab = b.dataset.tab; renderTab(); }));
  $("#theme-reset").addEventListener("click", async () => { applyTheme(await call("reset_theme")); renderThemesPage(); toast("Tweaks removed"); });

  $("#demo-toggle").addEventListener("change", async (e) => {
    await attempt(call("set_demo", { demo: e.target.checked }), e.target.checked ? "Demo mode on" : "Using your hardware");
    await loadInfo();
  });
  $("#quit-btn").addEventListener("click", () => call("quit"));

  const peek = () => document.body.classList.toggle("peek");
  $("#peek-btn").addEventListener("click", peek);
  $(".backdrop").addEventListener("click", () => document.body.classList.remove("peek"));
  addEventListener("keydown", (e) => {
    if (e.target.matches("input, select, textarea")) return;
    if (e.key === "Escape") document.body.classList.remove("peek");
    else if (e.key === "p" || e.key === "P") peek();
    else if (/^[1-5]$/.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) goto(+e.key);
  });

  const w = B.win();
  if (w) {
    $("#win-min").addEventListener("click", () => w.minimize());
    $("#win-max").addEventListener("click", () => w.toggleMaximize());
    $("#win-close").addEventListener("click", () => w.close());
  } else $(".winctl").style.display = "none";

  // Parallax follows the pointer, scaled by the theme's parallax setting.
  let raf = 0;
  addEventListener("pointermove", (e) => {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      const k = parseFloat(cssVar("--ember-parallax")) || 0;
      const dx = (e.clientX / innerWidth - 0.5) * -28 * k, dy = (e.clientY / innerHeight - 0.5) * -20 * k;
      document.documentElement.style.setProperty("--px", `${dx.toFixed(1)}px`);
      document.documentElement.style.setProperty("--py", `${dy.toFixed(1)}px`);
    });
  });

  B.onDrop(async (p) => {
    if (p.type === "enter" || p.type === "over") document.body.classList.add("dropping");
    else if (p.type === "leave") document.body.classList.remove("dropping");
    else if (p.type === "drop") {
      document.body.classList.remove("dropping");
      try { applyTheme(await call("add_wallpapers", { paths: p.paths })); toast("Wallpapers added"); if (state.ws === 4) renderTab(); }
      catch (e) { toast(String(e), "error"); }
    }
  });

  addEventListener("resize", debounce(() => { refreshSegments(); drawGraph(); }, 100));
  const clock = () => ($("#bar-clock").textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
  clock(); setInterval(clock, 15000);
}

async function loadInfo() {
  state.info = await call("get_info");
  state.aura = state.info.aura;
  state.zones = state.info.zones;
  onMode(state.info.mode);
  renderSettings(); renderEffects(); syncAuraUI(); renderZonePanel(); renderDevices(); applyAccess();
}

async function boot() {
  await B.ready;
  buildLaptop();
  wire();
  const theme = await call("get_theme");
  // Shuffle-on-launch picks a different wallpaper each start.
  if (theme.theme.wallpaper.mode === "shuffle_on_launch" && theme.wallpapers.length > 1) {
    const pick = theme.wallpapers[(Math.random() * theme.wallpapers.length) | 0];
    applyTheme(await call("set_wallpaper", { id: pick.id }));
  } else applyTheme(theme);
  await loadInfo();
  B.on("sensors", onSensors);
  B.on("mode", onMode);
  B.on("watchdog", (msg) => { toast(msg, "error"); if (state.ws === 2) loadCurves(); });
  onSensors(await call("get_sensors"));
  $(`.ws[data-ws="1"]`).classList.add("active");
  $(`.ws-btn[data-ws="1"]`).classList.add("active");
  requestAnimationFrame(refreshSegments);
  embers.run();
  document.body.classList.add("ready");
}
boot().catch((e) => toast(`Ember couldn't start: ${e}`, "error"));
