// Bridge between the UI and Ember's Rust core.
// Inside the desktop app it calls Tauri commands; in a plain browser it runs a
// small simulated laptop so the interface can be previewed and designed.
"use strict";

(function () {
  const T = window.__TAURI__;
  const listeners = {};
  const emit = (ev, payload) => (listeners[ev] || []).forEach((f) => f(payload));

  if (T) {
    window.bridge = {
      native: true,
      call: (cmd, args) => T.core.invoke(cmd, args || {}),
      on: (ev, f) => T.event.listen(ev, (e) => f(e.payload)),
      fileUrl: (p) => T.core.convertFileSrc(p),
      win: () => T.window.getCurrentWindow(),
      onDrop: (f) => T.webview.getCurrentWebview().onDragDropEvent((e) => f(e.payload)),
      ready: Promise.resolve(),
    };
    return;
  }

  // ------------------------------------------------------------ browser demo
  const ready = new Promise((resolve) => {
    const s = document.createElement("script");
    s.src = "js/demo-data.js";
    s.onload = resolve;
    s.onerror = resolve;
    document.head.appendChild(s);
  });

  const hex2rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); };
  const lum = (h) => { const [r, g, b] = hex2rgb(h).map(lin); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const num = (v) => String(+v.toFixed(3));

  // Mirror of crates/ember-theme/src/css.rs, used only by this preview.
  function cssFromTheme(t) {
    const out = [];
    const line = (k, v) => out.push(`  --ember-${k}: ${v};`);
    for (const [k, h] of Object.entries(t.palette)) { line(k, h); line(`${k}-rgb`, hex2rgb(h).join(" ")); }
    const p = t.palette;
    line("on-accent", ratio(p.crust, p.accent) >= ratio(p.text, p.accent) ? p.crust : p.text);
    const ty = t.typography, s = t.shape, m = t.motion, l = t.layout, w = t.wallpaper;
    line("font-ui", `'${ty.ui_font}', system-ui, sans-serif`);
    line("font-mono", `'${ty.mono_font}', ui-monospace, monospace`);
    line("scale", num(ty.scale_percent / 100)); line("density", ty.density);
    line("heading-weight", ty.heading_weight); line("body-weight", ty.body_weight);
    line("num-tracking", `${num(ty.numeric_letter_spacing_em)}em`);
    line("radius", `${s.radius_px}px`);
    line("radius-card", `${s.radius_card_px ?? s.radius_px}px`);
    line("radius-button", `${s.radius_button_px ?? s.radius_px}px`);
    line("radius-input", `${s.radius_input_px ?? s.radius_px}px`);
    line("border-width", `${s.border_width_px}px`); line("border-color", `var(--ember-${s.border_role})`);
    line("card-opacity", num(s.card_opacity)); line("blur", `${s.blur_px}px`);
    line("shadow-depth", s.shadow_depth); line("card-style", s.card_style);
    line("dur", `${m.speed <= 0 ? 0 : Math.round(220 / m.speed)}ms`);
    line("ease", { spring: "cubic-bezier(0.34, 1.56, 0.64, 1)", ease_out: "cubic-bezier(0.22, 1, 0.36, 1)", linear: "linear" }[m.easing]);
    line("page-transitions", +m.page_transitions); line("number-tween", +m.number_tween); line("hover-micro", +m.hover_micro);
    line("rail-width", `${l.rail_width_px}px`); line("rail-collapsed", +l.rail_collapsed);
    line("overview-columns", l.overview_columns); line("show-graphs", +l.show_graphs); line("compact", +l.compact);
    line("overlay-dim", num(w.overlay_dim)); line("backdrop-blur", `${w.backdrop_blur_px}px`);
    line("parallax", num(m.speed <= 0 ? 0 : w.parallax));
    return out.join("\n") + "\n";
  }

  const deepMerge = (a, b) => {
    for (const [k, v] of Object.entries(b)) {
      if (v && typeof v === "object" && !Array.isArray(v) && a[k] && typeof a[k] === "object") deepMerge(a[k], v);
      else a[k] = v;
    }
    return a;
  };
  const clone = (o) => JSON.parse(JSON.stringify(o));

  const st = {
    theme: "catppuccin-mocha", overrides: {}, wallpaper: null, mode: "balanced",
    aura: { effect: "static", color: { r: 203, g: 166, b: 247 }, color2: { r: 245, g: 194, b: 231 }, speed: "normal", brightness: 2 },
    zones: Object.fromEntries(["keyboard", "logo", "lightbar", "lid", "rear"].map((z) => [z, { boot: true, awake: true, sleep: false, shutdown: false }])),
    curves: {}, cpu: 54, gpu: 47, t0: performance.now(), demo: true,
    per_key: { enabled: false, base: { r: 203, g: 166, b: 247 }, keys: {} },
  };
  const reference = () => ({ points: [30, 40, 50, 60, 70, 80, 90, 100].map((t, i) => ({ temp_c: t, duty: [0, 10, 20, 35, 55, 65, 80, 100][i] })) });
  const shift = { silent: -10, balanced: 0, turbo: 15 };
  const factory = (mode) => { const c = reference(); c.points.forEach((p) => (p.duty = Math.max(0, Math.min(100, p.duty + shift[mode])))); return c; };
  const curve = (fan) => st.curves[`${st.mode}-${fan}`] || factory(st.mode);
  const dutyAt = (c, t) => {
    const p = c.points; if (t <= p[0].temp_c) return p[0].duty;
    for (let i = 1; i < 8; i++) if (t <= p[i].temp_c) return p[i - 1].duty + (t - p[i - 1].temp_c) / (p[i].temp_c - p[i - 1].temp_c) * (p[i].duty - p[i - 1].duty);
    return p[7].duty;
  };

  const themeEntry = (id) => (window.EMBER_DEMO?.themes || []).find((t) => t.card.id === id) || window.EMBER_DEMO?.themes[1];
  function payload() {
    const e = themeEntry(st.theme);
    const t = clone(e.theme);
    if (st.overrides[st.theme]) deepMerge(t, clone(st.overrides[st.theme]));
    const walls = (t.wallpaper.items || []).map((i) => ({ id: i.id, path: "../assets/wallpapers/" + i.path, mood: i.mood, overlay_dim: i.overlay_dim ?? t.wallpaper.overlay_dim, in_gallery: true }));
    const chosen = walls.find((w) => w.id === st.wallpaper) || walls.find((w) => w.id === t.wallpaper.default) || walls[0] || null;
    return { id: t.meta.id, css: cssFromTheme(t), theme: t, issues: [], wallpapers: walls, wallpaper: chosen, notice: null, customized: !!st.overrides[st.theme] };
  }

  function sensors() {
    const t = (performance.now() - st.t0) / 1000;
    const heat = { silent: 0, balanced: 6, turbo: 14 }[st.mode];
    st.cpu += (48 + heat + 10 + 6 * Math.sin(t / 7) + 3 * Math.sin(t * 1.3) - st.cpu) * 0.18;
    st.gpu += (44 + heat * 0.8 + 4 * Math.sin(t / 11) - st.gpu) * 0.12;
    return {
      cpu_temp_c: st.cpu, gpu_temp_c: st.gpu,
      cpu_fan_rpm: Math.round(dutyAt(curve("cpu"), st.cpu) * 62 / 100) * 100,
      gpu_fan_rpm: Math.round(dutyAt(curve("gpu"), st.gpu) * 60 / 100) * 100,
      cpu_usage_pct: 22 + 14 * Math.abs(Math.sin(t / 3)), cpu_freq_mhz: 3044 + Math.round(400 * Math.sin(t / 4)),
      gpu_usage_pct: 18 + 10 * Math.abs(Math.sin(t / 5)), gpu_clock_mhz: 1380, gpu_mem_clock_mhz: 6951, gpu_power_w: 35 + heat,
      ram_used_gb: 18.8, ram_total_gb: 31.8, disk_used_gb: 571, disk_total_gb: 1430,
      sources: { cpu_temp: "simulated", gpu_temp: "simulated", fans: "simulated", gpu_stats: "simulated" },
    };
  }

  const handlers = {
    get_info: () => ({
      device: {
        product: "Demo laptop (browser preview)", cpu_name: "Intel Core i9-10980HK", gpu_name: "NVIDIA GeForce RTX 2080 Super",
        backend: "simulated", platform: "linux", verified: null,
        lighting_devices: [
          { id: "demo-keyboard", name: "Laptop keyboard, logo & lightbar", kind: "laptop_keyboard", controllable: true },
          { id: "demo-mouse", name: "Gaming mouse", kind: "mouse", controllable: false },
        ],
      },
      can_write: true, mode: st.mode, aura: clone(st.aura), zones: clone(st.zones), demo: true, version: "0.3.0 (preview)",
      keyboard: window.EMBER_KEYBOARD || null, per_key: clone(st.per_key),
    }),
    get_sensors: sensors,
    set_mode: ({ mode }) => { st.mode = mode; emit("mode", mode); },
    get_curves: () => ({ mode: st.mode, cpu: curve("cpu"), gpu: curve("gpu"), factory_cpu: factory(st.mode), factory_gpu: factory(st.mode), safety_from_c: 85, hard_limit_c: 95 }),
    set_curve: ({ fan, points }) => {
      const f = factory(st.mode); let raised = false;
      const pts = points.map((p) => ({ ...p }));
      pts.forEach((p) => { if (p.temp_c >= 85) { const fl = Math.ceil(dutyAt(f, p.temp_c)); if (p.duty < fl) { p.duty = fl; raised = true; } } });
      for (let i = 1; i < 8; i++) if (pts[i].duty < pts[i - 1].duty) { pts[i].duty = pts[i - 1].duty; raised = true; }
      st.curves[`${st.mode}-${fan}`] = { points: pts };
      return { applied: { points: pts }, raised_for_safety: raised };
    },
    reset_curves: () => { for (const k of Object.keys(st.curves)) if (k.startsWith(st.mode)) delete st.curves[k]; },
    set_aura: ({ aura }) => { st.aura = aura; st.per_key.enabled = false; },
    set_per_key: ({ perKey }) => { st.per_key = clone(perKey); },
    set_power_zones: ({ zones }) => { st.zones = zones; },
    set_demo: () => {},
    list_themes: () => (window.EMBER_DEMO?.themes || []).map((t) => ({ ...t.card, customized: !!st.overrides[t.card.id] })),
    get_theme: payload,
    set_theme: ({ id }) => { st.theme = id; st.wallpaper = null; return payload(); },
    set_auto_theme: () => { throw "Auto from wallpaper needs the desktop app."; },
    update_theme: ({ patch }) => { st.overrides[st.theme] = deepMerge(st.overrides[st.theme] || {}, patch); return payload(); },
    reset_theme: () => { delete st.overrides[st.theme]; return payload(); },
    set_wallpaper: ({ id }) => { st.wallpaper = id; return payload(); },
    add_wallpapers: () => { throw "Adding wallpapers needs the desktop app."; },
    open_wallpaper_folder: () => { throw "Opening folders needs the desktop app."; },
    quit: () => {},
  };

  setInterval(() => emit("sensors", sensors()), 1000);

  window.bridge = {
    native: false,
    call: async (cmd, args) => {
      await ready;
      const h = handlers[cmd];
      if (!h) throw `Unknown command ${cmd}`;
      return h(args || {});
    },
    on: (ev, f) => { (listeners[ev] = listeners[ev] || []).push(f); return Promise.resolve(() => {}); },
    fileUrl: (p) => new URL(p, location.href).href,
    win: () => null,
    onDrop: () => {},
    ready,
  };
})();
