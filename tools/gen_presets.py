#!/usr/bin/env python3
"""Generate crates/ember-theme/src/presets/*.toml from upstream palettes.

Every colour below is copied from the upstream palette named in `source`.
Where an upstream colour fails one of Ember's readability rules, the script
nudges it (OKLab lightness only) and leaves a `# nudged from #xxxxxx` comment,
exactly as the theme-engine plan prescribes. Run from the repo root:

    python3 tools/gen_presets.py
"""
import math
import os

ROLES = ["base", "mantle", "crust", "surface0", "surface1", "surface2",
         "overlay0", "overlay1", "overlay2", "text", "subtext0", "subtext1",
         "accent", "accent2", "success", "warning", "danger"]

RULES = [("text", "base", 4.5), ("text", "surface0", 4.5), ("subtext0", "base", 4.5),
         ("subtext1", "surface0", 4.5), ("accent", "base", 3.0), ("success", "base", 3.0),
         ("warning", "base", 3.0), ("danger", "base", 3.0)]

# ---------------------------------------------------------------- colour math
def hx(h):
    h = h.lstrip("#"); return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))
def to_hex(c): return "#%02x%02x%02x" % c
def lin(v):
    v /= 255; return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
def unlin(v):
    v = min(1, max(0, v)); s = v * 12.92 if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055
    return int(round(min(255, max(0, s * 255))))
def lum(c): r, g, b = (lin(x) for x in c); return 0.2126 * r + 0.7152 * g + 0.0722 * b
def ratio(a, b):
    la, lb = lum(a), lum(b); hi, lo = max(la, lb), min(la, lb); return (hi + 0.05) / (lo + 0.05)
def oklab(c):
    r, g, b = (lin(x) for x in c)
    l = (0.4122214708*r + 0.5363325363*g + 0.0514459929*b) ** (1/3)
    m = (0.2119034982*r + 0.6806995451*g + 0.1073969566*b) ** (1/3)
    s = (0.0883024619*r + 0.2817188376*g + 0.6299787005*b) ** (1/3)
    return (0.2104542553*l + 0.7936177850*m - 0.0040720468*s,
            1.9779984951*l - 2.4285922050*m + 0.4505937099*s,
            0.0259040371*l + 0.7827717662*m - 0.8086757660*s)
def from_oklab(o):
    L, A, B = o
    l = (L + 0.3963377774*A + 0.2158037573*B) ** 3
    m = (L - 0.1055613458*A - 0.0638541728*B) ** 3
    s = (L - 0.0894841775*A - 1.2914855480*B) ** 3
    return (unlin(4.0767416621*l - 3.3077115913*m + 0.2309699292*s),
            unlin(-1.2684380046*l + 2.6097574011*m - 0.3413193965*s),
            unlin(-0.0041960863*l - 0.7034186147*m + 1.7076147010*s))
def nudge(fg, bg, mn):
    """Same algorithm as color::nudge_to_contrast."""
    if ratio(fg, bg) >= mn: return fg
    o = oklab(fg); d = 1 if oklab(bg)[0] < 0.6 else -1
    for dr in (d, -d):
        L = o[0]
        while True:
            L = min(1, max(0, L + 0.01 * dr)); c = from_oklab((L, o[1], o[2]))
            if ratio(c, bg) >= mn: return c
            if L <= 0 or L >= 1: break
    return (255, 255, 255) if ratio((255,)*3, bg) > ratio((0,)*3, bg) else (0, 0, 0)

# ---------------------------------------------------------------- palettes
# Order of each list follows ROLES.
P = {}
def add(id, name, app, mood, src, lic, cols, gallery=False):
    P[id] = dict(name=name, app=app, mood=mood, src=src, lic=lic,
                 cols=dict(zip(ROLES, cols)), gallery=gallery)

RP = "https://rosepinetheme.com/palette/"
add("rose-pine", "Rosé Pine", "dark", "muted", RP, "MIT",
    ["#191724", "#191724", "#191724", "#1f1d2e", "#26233a", "#403d52", "#524f67", "#6e6a86", "#908caa",
     "#e0def4", "#908caa", "#908caa", "#c4a7e7", "#ebbcba", "#9ccfd8", "#f6c177", "#eb6f92"])
add("catppuccin-mocha", "Catppuccin Mocha", "dark", "muted", "https://catppuccin.com/palette", "MIT",
    ["#1e1e2e", "#181825", "#11111b", "#313244", "#45475a", "#585b70", "#6c7086", "#7f849c", "#9399b2",
     "#cdd6f4", "#a6adc8", "#bac2de", "#cba6f7", "#f5c2e7", "#a6e3a1", "#f9e2af", "#f38ba8"], gallery=True)
add("catppuccin-macchiato", "Catppuccin Macchiato", "dark", "muted", "https://catppuccin.com/palette", "MIT",
    ["#24273a", "#1e2030", "#181926", "#363a4f", "#494d64", "#5b6078", "#6e738d", "#8087a2", "#939ab7",
     "#cad3f5", "#a5adcb", "#b8c0e0", "#c6a0f6", "#f5bde6", "#a6da95", "#eed49f", "#ed8796"], gallery=True)
add("tokyo-night", "Tokyo Night", "dark", "muted", "https://github.com/folke/tokyonight.nvim", "Apache-2.0",
    ["#1a1b26", "#16161e", "#0c0e14", "#292e42", "#3b4261", "#414868", "#545c7e", "#565f89", "#737aa2",
     "#c0caf5", "#9aa5ce", "#a9b1d6", "#7aa2f7", "#bb9af7", "#9ece6a", "#e0af68", "#f7768e"])
add("kanagawa", "Kanagawa Wave", "dark", "muted", "https://github.com/rebelot/kanagawa.nvim", "MIT",
    ["#1f1f28", "#1a1a22", "#16161d", "#2a2a37", "#363646", "#54546d", "#727169", "#717c7c", "#9cabca",
     "#dcd7ba", "#938aa9", "#c8c093", "#7e9cd8", "#d27e99", "#98bb6c", "#e6c384", "#e46876"])
add("nord", "Nord", "dark", "muted", "https://www.nordtheme.com/docs/colors-and-palettes", "MIT",
    ["#2e3440", "#2e3440", "#2e3440", "#3b4252", "#434c5e", "#4c566a", "#4c566a", "#616e88", "#616e88",
     "#eceff4", "#d8dee9", "#e5e9f0", "#88c0d0", "#81a1c1", "#a3be8c", "#ebcb8b", "#bf616a"])
add("everforest", "Everforest Dark", "dark", "muted", "https://github.com/sainnhe/everforest", "MIT",
    ["#2d353b", "#232a2e", "#232a2e", "#343f44", "#3d484d", "#475258", "#7a8478", "#859289", "#9da9a0",
     "#d3c6aa", "#9da9a0", "#9da9a0", "#a7c080", "#83c092", "#a7c080", "#dbbc7f", "#e67e80"])
add("rose-pine-moon", "Rosé Pine Moon", "dark", "muted", RP, "MIT",
    ["#232136", "#232136", "#232136", "#2a273f", "#393552", "#44415a", "#56526e", "#6e6a86", "#908caa",
     "#e0def4", "#908caa", "#908caa", "#c4a7e7", "#ea9a97", "#9ccfd8", "#f6c177", "#eb6f92"])
add("catppuccin-frappe", "Catppuccin Frappé", "dark", "muted", "https://catppuccin.com/palette", "MIT",
    ["#303446", "#292c3c", "#232634", "#414559", "#51576d", "#626880", "#737994", "#838ba7", "#949cbb",
     "#c6d0f5", "#a5adce", "#b5bfe2", "#ca9ee6", "#f4b8e4", "#a6d189", "#e5c890", "#e78284"], gallery=True)
add("gruvbox-dark", "Gruvbox Dark", "dark", "vivid", "https://github.com/morhetz/gruvbox", "MIT",
    ["#282828", "#1d2021", "#1d2021", "#3c3836", "#504945", "#665c54", "#7c6f64", "#928374", "#a89984",
     "#ebdbb2", "#bdae93", "#d5c4a1", "#fe8019", "#8ec07c", "#b8bb26", "#fabd2f", "#fb4934"])
add("dracula", "Dracula", "dark", "vivid", "https://draculatheme.com/contribute", "MIT",
    ["#282a36", "#21222c", "#191a21", "#343746", "#424450", "#44475a", "#6272a4", "#6272a4", "#6272a4",
     "#f8f8f2", "#f8f8f2", "#f8f8f2", "#bd93f9", "#ff79c6", "#50fa7b", "#f1fa8c", "#ff5555"])
add("one-dark", "One Dark", "dark", "vivid", "https://github.com/atom/atom/tree/master/packages/one-dark-ui", "MIT",
    ["#282c34", "#21252b", "#181a1f", "#2c313a", "#3e4451", "#4b5263", "#5c6370", "#5c6370", "#828997",
     "#abb2bf", "#9da5b4", "#9da5b4", "#61afef", "#c678dd", "#98c379", "#e5c07b", "#e06c75"])
add("nightfox", "Nightfox", "dark", "vivid", "https://github.com/EdenEast/nightfox.nvim", "MIT",
    ["#192330", "#131a24", "#131a24", "#212e3f", "#29394f", "#39506d", "#71839b", "#738091", "#aeafb0",
     "#cdcecf", "#aeafb0", "#aeafb0", "#719cd6", "#9d79d6", "#81b29a", "#dbc074", "#d16983"])
add("palenight", "Palenight", "dark", "vivid", "https://github.com/material-theme/vsc-material-theme", "Apache-2.0",
    ["#292d3e", "#202331", "#202331", "#34324a", "#444267", "#4e5579", "#676e95", "#676e95", "#a6accd",
     "#eeffff", "#a6accd", "#bfc7d5", "#c792ea", "#82aaff", "#c3e88d", "#ffcb6b", "#f07178"])
add("material-ocean", "Material Ocean", "dark", "vivid", "https://github.com/material-theme/vsc-material-theme", "Apache-2.0",
    ["#0f111a", "#090b10", "#090b10", "#1a1c25", "#1f2233", "#464b5d", "#4b526d", "#464b5d", "#8f93a2",
     "#eeffff", "#8f93a2", "#8f93a2", "#80cbc4", "#82aaff", "#c3e88d", "#ffcb6b", "#f07178"])
add("ayu-mirage", "Ayu Mirage", "dark", "vivid", "https://github.com/ayu-theme/ayu-colors", "MIT",
    ["#1f2430", "#191e2a", "#191e2a", "#232834", "#34455a", "#5c6773", "#5c6773", "#707a8c", "#707a8c",
     "#d9d7ce", "#cbccc6", "#cbccc6", "#ffcc66", "#5ccfe6", "#bae67e", "#ffd580", "#f28779"])
add("monokai-pro", "Monokai Pro", "dark", "vivid", "https://monokai.pro/", "proprietary palette, colour values only",
    ["#2d2a2e", "#221f22", "#19181a", "#403e41", "#5b595c", "#727072", "#727072", "#939293", "#c1c0c0",
     "#fcfcfa", "#939293", "#c1c0c0", "#ffd866", "#ff6188", "#a9dc76", "#ffd866", "#ff6188"])
add("solarized-dark", "Solarized Dark", "dark", "vivid", "https://ethanschoonover.com/solarized/", "MIT",
    ["#002b36", "#002b36", "#002b36", "#073642", "#073642", "#586e75", "#586e75", "#657b83", "#839496",
     "#93a1a1", "#839496", "#93a1a1", "#268bd2", "#6c71c4", "#859900", "#b58900", "#dc322f"])
add("catppuccin-latte", "Catppuccin Latte", "light", "muted", "https://catppuccin.com/palette", "MIT",
    ["#eff1f5", "#e6e9ef", "#dce0e8", "#ccd0da", "#bcc0cc", "#acb0be", "#9ca0b0", "#8c8fa1", "#7c7f93",
     "#4c4f69", "#6c6f85", "#5c5f77", "#8839ef", "#ea76cb", "#40a02b", "#df8e1d", "#d20f39"])
add("rose-pine-dawn", "Rosé Pine Dawn", "light", "muted", RP, "MIT",
    ["#faf4ed", "#f2e9e1", "#dfdad9", "#f4ede8", "#dfdad9", "#cecacd", "#9893a5", "#797593", "#797593",
     "#575279", "#797593", "#797593", "#907aa9", "#d7827e", "#286983", "#ea9d34", "#b4637a"])
add("gruvbox-light", "Gruvbox Light", "light", "vivid", "https://github.com/morhetz/gruvbox", "MIT",
    ["#fbf1c7", "#f2e5bc", "#ebdbb2", "#ebdbb2", "#d5c4a1", "#bdae93", "#a89984", "#928374", "#7c6f64",
     "#3c3836", "#665c54", "#504945", "#af3a03", "#427b58", "#79740e", "#b57614", "#9d0006"])
add("solarized-light", "Solarized Light", "light", "vivid", "https://ethanschoonover.com/solarized/", "MIT",
    # surface0 = base3: Solarized has no lighter tone, and base2 cards would drop the pinned text below 4.5:1
    ["#fdf6e3", "#eee8d5", "#eee8d5", "#fdf6e3", "#eee8d5", "#93a1a1", "#93a1a1", "#839496", "#657b83",
     "#586e75", "#586e75", "#586e75", "#268bd2", "#6c71c4", "#859900", "#b58900", "#dc322f"])
add("papercolor-light", "PaperColor Light", "light", "vivid", "https://github.com/NLKNguyen/papercolor-theme", "MIT",
    ["#eeeeee", "#e4e4e4", "#d0d0d0", "#e4e4e4", "#d0d0d0", "#bcbcbc", "#878787", "#878787", "#878787",
     "#444444", "#444444", "#444444", "#005f87", "#d70087", "#008700", "#d75f00", "#af0000"])

ORDER = ["rose-pine", "catppuccin-mocha", "catppuccin-macchiato", "tokyo-night", "kanagawa", "nord",
         "everforest", "rose-pine-moon", "catppuccin-frappe", "gruvbox-dark", "dracula", "one-dark",
         "nightfox", "palenight", "material-ocean", "ayu-mirage", "monokai-pro", "solarized-dark",
         "catppuccin-latte", "rose-pine-dawn", "gruvbox-light", "solarized-light", "papercolor-light"]

# Owner's personal gallery (files are git-ignored; see assets/wallpapers/personal/).
GALLERY = [  # (file, mood, overlay_dim)
    ("swirly-painting.webp", "calm", None), ("night-cloud.jpg", "calm", None),
    ("oversized-cat.jpg", "calm", None), ("koi.jpg", "calm", None), ("fox.png", "calm", None),
    ("jellyfish.jpg", "calm", None), ("kitty.jpg", "calm", None), ("fishing.jpg", "calm", None),
    ("waterfall.png", "calm", None), ("whale.jpg", "bright", 0.45), ("waves.webp", "bright", 0.45),
    ("corals.jpg", "bright", 0.45), ("deer-glade.jpg", "bright", 0.45), ("cairn-shore.jpg", "bright", 0.45),
    ("kaiju.webp", "intense", None), ("dragon-fire.jpg", "intense", None),
]

def main():
    out = os.path.join("crates", "ember-theme", "src", "presets")
    os.makedirs(out, exist_ok=True)
    assert len(ORDER) == 23 and set(ORDER) == set(P)
    for id in ORDER:
        p = P[id]; cols = {k: hx(v) for k, v in p["cols"].items()}; notes = {}
        for _ in range(5):
            changed = False
            for fg, bg, mn in RULES:
                if ratio(cols[fg], cols[bg]) < mn:
                    notes.setdefault(fg, p["cols"][fg]); cols[fg] = nudge(cols[fg], cols[bg], mn); changed = True
            a = cols["accent"]
            label = "crust" if ratio(cols["crust"], a) >= ratio(cols["text"], a) else "text"
            if ratio(cols[label], a) < 4.5:
                notes.setdefault("accent", p["cols"]["accent"]); cols["accent"] = nudge(a, cols[label], 4.5); changed = True
            if not changed: break
        lines = [f"# {p['name']} — upstream palette: {p['src']} ({p['lic']})",
                 "# Generated by tools/gen_presets.py; edit the script, not this file.", "",
                 "[meta]", f'id = "{id}"', f'name = "{p["name"]}"', f'appearance = "{p["app"]}"',
                 f'mood = "{p["mood"]}"', f'source = "{p["src"]}"', "", "[palette]"]
        for r in ROLES:
            line = f'{r} = "{to_hex(cols[r])}"'
            if r in notes: line += f"  # nudged from {notes[r]}"
            lines.append(line)
        if p["gallery"]:
            lines += ["", "[wallpaper]", 'default = "swirly-painting"']
            for f, mood, dim in GALLERY:
                lines += ["", "[[wallpaper.items]]", f'id = "{f.rsplit(".", 1)[0]}"',
                          f'path = "personal/{f}"', f'mood = "{mood}"']
                if dim is not None: lines.append(f"overlay_dim = {dim}")
        with open(os.path.join(out, f"{id}.toml"), "w", encoding="utf-8") as fh:
            fh.write("\n".join(lines) + "\n")
        if notes: print(id, "nudged:", ", ".join(notes))
    with open("NOTICE.md", "w", encoding="utf-8") as fh:
        fh.write("# Third-party notices\n\n## Colour palettes\n\nEmber's built-in themes reuse colour values "
                 "from these palettes. Names belong to their authors.\n\n| Theme | Upstream | License |\n|---|---|---|\n")
        for id in ORDER:
            fh.write(f"| {P[id]['name']} | {P[id]['src']} | {P[id]['lic']} |\n")
        fh.write("\n## Hardware protocol reference\n\nEmber's hardware layer is an independent Rust implementation. "
                 "Device IDs and message layouts were learned from [G-Helper](https://github.com/seerge/g-helper) "
                 "(GPL-3.0) and [asusctl](https://gitlab.com/asus-linux/asusctl) (MPL-2.0); no source code was copied. The per-key keyboard layout (key positions and LED numbers) was worked out from the same two projects' public key maps.\n\n"
                 "## Fonts\n\nInter and JetBrains Mono, both SIL Open Font License 1.1.\n")

if __name__ == "__main__":
    main()
