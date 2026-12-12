# Ember Theme Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A platform-independent Rust library, `ember-theme`, that loads, validates, layers and exports Ember themes. It covers palette roles, the full customization surface, 23 built-in presets, wallpaper galleries, accent overrides, "Auto from wallpaper" extraction and CSS-variable output. It ships with a static HTML preview of every preset.

**Architecture:** One library crate inside a Cargo workspace. Themes are TOML files deserialized into typed structs and validated on load (ranges, all 17 roles present). Contrast is checked against a fixed rule table. Overrides are stored as partial TOML and deep-merged onto a base preset. The UI (plan #2) consumes only `to_css_vars()` and the public types, and never parses TOML itself.

**Tech Stack:** Rust 2021 (toolchain 1.97 present), `serde`, `toml`, `thiserror`, `image` (png/jpeg/webp only); dev: `tempfile`.

**Spec:** `docs/superpowers/specs/2026-12-12-ember-design.md` (§9 Themes, §9 Customization surface, §14 wallpaper rights)

## Global Constraints

- The crate uses no Windows or OS-specific APIs. It must build and test on Linux (`cargo test -p ember-theme`).
- Dependencies are limited to the Tech Stack list. No `rand`: k-means seeding uses a fixed-seed xorshift.
- Identifiers, file names and user-facing strings never use ASUS, ROG, Armoury Crate or NitroSense.
- There are exactly 17 palette roles, keyed: `base, mantle, crust, surface0, surface1, surface2, overlay0, overlay1, overlay2, text, subtext0, subtext1, accent, accent2, success, warning, danger`.
- Text contrast meets WCAG AA, at least 4.5:1, wherever text sits on cards and backgrounds (spec §9).
- Picking a wallpaper never changes palette values (spec §9 rules).
- Owner-supplied wallpapers live in `assets/wallpapers/personal/`, which is git-ignored and never committed or bundled (spec §14).
- Default fonts are OFL-licensed only: UI font `Inter`, mono font `JetBrains Mono`.
- The first-run default theme is `catppuccin-mocha`. The gallery order leads with the muted presets (spec §9 aesthetic lean).
- Commands run from the repo root `/home/claude/ember`.

## Review Focus

1. **A user theme file with a typo** (unknown role, missing role, unknown field, out-of-range value) must produce an error that names the exact field (e.g. `typography.scale_percent`). The app then falls back to `catppuccin-mocha` instead of crashing. Tests: Task 2 and Task 4.
2. **Hex written in different forms** (`#ABC`, `abc123` without `#`, uppercase) parses. Garbage (`#ggg`, `#12345`) is rejected with the bad value in the message. Test: Task 1.
3. **"Auto from wallpaper" on a near-monochrome or tiny image** (fewer distinct colors than clusters) still returns a palette that passes every contrast rule, and never panics. Test: Task 6.
4. **An accent override with poor contrast** is applied but reported, not silently accepted. When the base preset updates, the user's override still wins and the base's other changes flow through. Test: Task 5.
5. **Wallpaper paths with spaces or non-ASCII characters** (e.g. `C:\Users\Aditya Bhole\…`) resolve. A missing wallpaper file is skipped and listed, and the theme still loads. Test: Task 4.

---

## File Structure

```
Cargo.toml                         workspace (members = ["crates/*"])
.gitignore                         target/, out/, assets/wallpapers/personal/
NOTICE.md                          upstream palette attributions (name, URL, license)
assets/wallpapers/personal/        owner's 20 images (git-ignored)
crates/ember-theme/
  Cargo.toml
  src/lib.rs                       re-exports
  src/color.rs                     Rgb, hex, luminance, contrast, OKLab, nudge
  src/palette.rs                   Role, Palette
  src/theme.rs                     Theme + section structs, TOML I/O, validation, ThemeError
  src/contrast.rs                  rule table, check_contrast, on_accent
  src/presets.rs                   registry, order, default, load_theme_or_default
  src/presets/*.toml               23 preset files
  src/wallpaper.rs                 resolve_wallpapers
  src/overrides.rs                 ThemeOverride, apply, diff
  src/auto.rs                      extract_palette, auto_theme_from_image
  src/css.rs                       to_css_vars
  examples/preview.rs              writes out/preview.html
  tests/color.rs  tests/schema.rs  tests/contrast.rs  tests/presets.rs
  tests/overrides.rs  tests/auto.rs  tests/css.rs
```

---

### Task 1: Workspace and color math

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `crates/ember-theme/Cargo.toml`, `crates/ember-theme/src/lib.rs`, `crates/ember-theme/src/color.rs`
- Test: `crates/ember-theme/tests/color.rs`

**Interfaces:**
- Produces:
  - `pub struct Rgb { pub r: u8, pub g: u8, pub b: u8 }` (Copy, Clone, Debug, PartialEq, Eq, Hash). `impl FromStr for Rgb` (Err = `ColorError`). `Rgb::to_hex(&self) -> String` returns lowercase `#rrggbb`. Serde (de)serializes it as a hex string.
  - `pub enum ColorError { InvalidHex(String) }`, where the message includes the offending input.
  - `pub fn relative_luminance(c: Rgb) -> f64` (WCAG 2.x, linearization threshold 0.04045)
  - `pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64` (order-independent)
  - `pub struct Oklab { pub l: f64, pub a: f64, pub b: f64 }`; `pub fn to_oklab(c: Rgb) -> Oklab`; `pub fn from_oklab(o: Oklab) -> Rgb` (clamps to gamut)
  - `pub fn nudge_to_contrast(fg: Rgb, bg: Rgb, min: f64) -> Rgb` moves fg's OKLab L away from bg's L in 0.01 steps, keeping a and b, until the contrast is at least `min` or L reaches 0 or 1.

- [ ] **Step 1: Create the workspace.** Root `Cargo.toml` has `[workspace] members = ["crates/*"] resolver = "2"`. In `.gitignore`: `target/`, `out/`, `assets/wallpapers/personal/`. In the crate's `Cargo.toml`: `serde = { version = "1", features = ["derive"] }`, `toml = "0.8"`, `thiserror = "1"`, `image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }`, dev `tempfile = "3"`. Set a local git identity: `git config user.name "Aditya Bhole"` and `git config user.email "ember@localhost"`.

- [ ] **Step 2: Write the failing tests** in `tests/color.rs`:

```rust
use ember_theme::color::*;
fn rgb(s: &str) -> Rgb { s.parse().unwrap() }
fn r2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }

#[test] fn hex_forms_parse() {
    assert_eq!(rgb("#ABC"), Rgb { r: 0xaa, g: 0xbb, b: 0xcc });
    assert_eq!(rgb("abc123"), Rgb { r: 0xab, g: 0xc1, b: 0x23 });
    assert_eq!(rgb("#1E1E2E").to_hex(), "#1e1e2e");
}
#[test] fn bad_hex_names_the_input() {
    for bad in ["#ggg", "#12345", "", "#1234567"] {
        let e = bad.parse::<Rgb>().unwrap_err().to_string();
        assert!(e.contains(bad), "{e}");
    }
}
#[test] fn wcag_reference_values() {
    assert_eq!(r2(contrast_ratio(rgb("#000000"), rgb("#ffffff"))), 21.0);
    assert_eq!(r2(contrast_ratio(rgb("#1e1e2e"), rgb("#cdd6f4"))), 11.34);
    assert_eq!(r2(contrast_ratio(rgb("#cdd6f4"), rgb("#1e1e2e"))), 11.34);
    assert_eq!(r2(contrast_ratio(rgb("#fdf6e3"), rgb("#657b83"))), 4.13);
    assert_eq!(r2(contrast_ratio(rgb("#777777"), rgb("#ffffff"))), 4.48);
    assert!((relative_luminance(rgb("#1e1e2e")) - 0.01402).abs() < 1e-5);
}
#[test] fn oklab_round_trip_within_one() {
    for h in ["#1e1e2e", "#cba6f7", "#a6e3a1", "#ffffff", "#000000", "#fe8019"] {
        let c = rgb(h); let back = from_oklab(to_oklab(c));
        for (x, y) in [(c.r, back.r), (c.g, back.g), (c.b, back.b)] {
            assert!((x as i16 - y as i16).abs() <= 1, "{h}");
        }
    }
}
#[test] fn nudge_reaches_target_on_dark_and_light() {
    let n = nudge_to_contrast(rgb("#45475a"), rgb("#1e1e2e"), 4.5);
    assert!(contrast_ratio(n, rgb("#1e1e2e")) >= 4.5);
    let m = nudge_to_contrast(rgb("#657b83"), rgb("#fdf6e3"), 4.5);
    assert!(contrast_ratio(m, rgb("#fdf6e3")) >= 4.5);
}
```

- [ ] **Step 3: Run the tests to confirm they fail.** Run `cargo test -p ember-theme --test color`. Expected: compile error, `color` module not found.

- [ ] **Step 4: Implement `color.rs`** with the interfaces above. Use the standard Björn Ottosson OKLab matrices (linear sRGB ↔ LMS ↔ OKLab). Export the module as `pub mod color` from `lib.rs`.

- [ ] **Step 5: Run the tests to confirm they pass.** Run `cargo test -p ember-theme --test color`. Expected: 5 passed.

- [ ] **Step 6: Commit.**
```bash
git add Cargo.toml .gitignore crates/ember-theme
git commit -m "theme: workspace and color math (hex, WCAG contrast, OKLab)"
```

---

### Task 2: Palette, theme schema, TOML I/O and validation

**Files:**
- Create: `src/palette.rs`, `src/theme.rs`; modify `src/lib.rs`
- Test: `tests/schema.rs`, plus fixture strings inline

**Interfaces:**
- Consumes: `Rgb` (Task 1)
- Produces:
  - `pub enum Role { Base, Mantle, Crust, Surface0, Surface1, Surface2, Overlay0, Overlay1, Overlay2, Text, Subtext0, Subtext1, Accent, Accent2, Success, Warning, Danger }` (Copy, Ord, Hash). `Role::ALL: [Role; 17]`. `Role::key(self) -> &'static str` returns the spec keys. `impl FromStr`.
  - `pub struct Palette` with `get(&self, Role) -> Rgb` and `set(&mut self, Role, Rgb)`. Serde uses a TOML table keyed by role.
  - `pub struct Theme { pub meta: Meta, pub palette: Palette, pub typography: Typography, pub shape: Shape, pub motion: Motion, pub layout: Layout, pub wallpaper: WallpaperSettings }`. Implements PartialEq, Clone and Debug.
  - `Theme::from_toml_str(s: &str) -> Result<Theme, ThemeError>` (parses, then validates) and `Theme::to_toml_string(&self) -> String`.
  - `pub enum ThemeError { Parse(String), InvalidColor { field: String, value: String }, MissingRole(String), UnknownRole(String), OutOfRange { field: String, value: String, min: String, max: String } }` (thiserror; every message includes the field path).

**Section fields, defaults and ranges.** Every section except `meta` and `palette` is optional (`#[serde(default)]`), and all structs are `deny_unknown_fields`. Enums are serialized in snake_case.

| Section | Field | Type | Default | Range / values |
|---|---|---|---|---|
| meta | id, name | String | (required) | non-empty |
| meta | appearance | `Appearance` | (required) | `dark`, `light` |
| meta | mood | `Mood` | `muted` | `muted`, `vivid` |
| meta | source | Option<String> | None | upstream URL |
| typography | ui_font / mono_font | String | `Inter` / `JetBrains Mono` | non-empty |
| typography | scale_percent | u16 | 100 | 75..=150 |
| typography | density | `Density` | `cozy` | `compact`, `cozy`, `comfortable` |
| typography | heading_weight / body_weight | u16 | 600 / 400 | 100..=900, multiple of 100 |
| typography | numeric_letter_spacing_em | f32 | -0.02 | -0.1..=0.2 |
| shape | radius_px | u8 | 14 | 0..=32 |
| shape | radius_card_px / radius_button_px / radius_input_px | Option<u8> | None | 0..=32 |
| shape | border_width_px | u8 | 1 | 0..=4 |
| shape | border_role | `Role` | `surface1` | any role |
| shape | card_opacity | f32 | 0.72 | 0.0..=1.0 |
| shape | blur_px | u8 | 24 | 0..=64 |
| shape | shadow_depth | u8 | 1 | 0..=3 |
| shape | card_style | `CardStyle` | `flat` | `flat`, `gradient` |
| motion | speed | f32 | 1.0 | 0.0..=2.0 (0 = reduced motion) |
| motion | page_transitions / number_tween / hover_micro | bool | true | |
| motion | easing | `Easing` | `spring` | `spring`, `linear`, `ease_out` |
| layout | rail_collapsed | bool | false | |
| layout | rail_width_px | u16 | 220 | 160..=320 |
| layout | overview_columns | u8 | 3 | 2..=4 |
| layout | show_graphs / compact | bool | true / false | |
| wallpaper | mode | `WallpaperMode` | `fixed` | `fixed`, `shuffle_on_launch`, `cycle` |
| wallpaper | cycle_minutes | u16 | 30 | 1..=1440 |
| wallpaper | overlay_dim | f32 | 0.35 | 0.0..=0.9 |
| wallpaper | backdrop_blur_px | u8 | 32 | 0..=96 |
| wallpaper | parallax | f32 | 0.4 | 0.0..=1.0 |
| wallpaper | default | Option<String> | None | must match an item id if set |
| wallpaper | items | Vec<`WallpaperItem`> | [] | |
| wallpaper.items[] | id, path | String | (required) | `path` is relative to the wallpaper root |
| wallpaper.items[] | mood | `WallpaperMood` | `calm` | `calm`, `bright`, `intense` |
| wallpaper.items[] | overlay_dim | Option<f32> | None | 0.0..=0.9 |

- [ ] **Step 1: Write the failing tests** in `tests/schema.rs`. Define a `MOCHA_MIN` const holding only `[meta]` (id `t`, name `T`, appearance `dark`) and `[palette]` with the Catppuccin Mocha values from Task 4.

```rust
#[test] fn minimal_theme_gets_defaults() {
    let t = Theme::from_toml_str(MOCHA_MIN).unwrap();
    assert_eq!(t.typography.scale_percent, 100);
    assert_eq!(t.shape.radius_px, 14);
    assert_eq!(t.motion.easing, Easing::Spring);
    assert_eq!(t.palette.get(Role::Accent).to_hex(), "#cba6f7");
}
#[test] fn round_trip_is_lossless() {
    let t = Theme::from_toml_str(MOCHA_MIN).unwrap();
    assert_eq!(Theme::from_toml_str(&t.to_toml_string()).unwrap(), t);
}
#[test] fn missing_role_named() {
    let s = MOCHA_MIN.replace("accent2 = \"#f5c2e7\"\n", "");
    assert!(matches!(Theme::from_toml_str(&s), Err(ThemeError::MissingRole(r)) if r == "accent2"));
}
#[test] fn unknown_role_named() {
    let s = MOCHA_MIN.replace("[palette]\n", "[palette]\nsurfce0 = \"#000000\"\n");
    assert!(matches!(Theme::from_toml_str(&s), Err(ThemeError::UnknownRole(r)) if r == "surfce0"));
}
#[test] fn out_of_range_names_field() {
    let s = format!("{MOCHA_MIN}\n[typography]\nscale_percent = 400\n");
    let e = Theme::from_toml_str(&s).unwrap_err();
    assert!(matches!(&e, ThemeError::OutOfRange { field, .. } if field == "typography.scale_percent"));
}
#[test] fn bad_color_names_field() {
    let s = MOCHA_MIN.replace("\"#cba6f7\"", "\"#zzz\"");
    assert!(matches!(Theme::from_toml_str(&s), Err(ThemeError::InvalidColor { field, value }) if field == "palette.accent" && value == "#zzz"));
}
#[test] fn unknown_field_is_parse_error_mentioning_it() {
    let s = format!("{MOCHA_MIN}\n[shape]\nradus_px = 3\n");
    assert!(matches!(Theme::from_toml_str(&s), Err(ThemeError::Parse(m)) if m.contains("radus_px")));
}
#[test] fn heading_weight_must_be_hundreds() {
    let s = format!("{MOCHA_MIN}\n[typography]\nheading_weight = 650\n");
    assert!(matches!(Theme::from_toml_str(&s), Err(ThemeError::OutOfRange { field, .. }) if field == "typography.heading_weight"));
}
#[test] fn default_wallpaper_must_exist() {
    let s = format!("{MOCHA_MIN}\n[wallpaper]\ndefault = \"nope\"\n");
    assert!(Theme::from_toml_str(&s).is_err());
}
```

- [ ] **Step 2: Run the tests to confirm they fail.** Run `cargo test -p ember-theme --test schema`. Expected: compile errors, types not found.

- [ ] **Step 3: Implement `palette.rs` and `theme.rs`.** `Palette` deserializes through an intermediate `BTreeMap<String, String>`. That is how it can report `UnknownRole` and `MissingRole` by key, and `InvalidColor { field: "palette.<key>" }`. It needs a custom `Deserialize`, or a raw struct converted in `from_toml_str`. Validation is one `fn validate(&self) -> Result<(), ThemeError>` that walks the range table above.

- [ ] **Step 4: Run the tests to confirm they pass.** Run `cargo test -p ember-theme --test schema`. Expected: 9 passed.

- [ ] **Step 5: Commit.**
```bash
git add crates/ember-theme
git commit -m "theme: palette roles, theme schema, TOML I/O, field-named validation"
```

---

### Task 3: Contrast rules

**Files:**
- Create: `src/contrast.rs`
- Test: `tests/contrast.rs`

**Interfaces:**
- Consumes: `Palette`, `Role`, `contrast_ratio`
- Produces:
  - `pub struct ContrastIssue { pub fg: Role, pub bg: Role, pub ratio: f64, pub min: f64 }`
  - `pub fn check_contrast(p: &Palette) -> Vec<ContrastIssue>`, empty when everything passes
  - `pub fn on_accent(p: &Palette) -> Rgb` returns whichever of `Crust` or `Text` has the higher contrast against `Accent` (used for labels on accent-filled buttons)

**Rule table (fixed):**

| fg | bg | min |
|---|---|---|
| text | base | 4.5 |
| text | surface0 | 4.5 |
| subtext0 | base | 4.5 |
| subtext1 | surface0 | 4.5 |
| accent | base | 3.0 |
| success | base | 3.0 |
| warning | base | 3.0 |
| danger | base | 3.0 |
| on_accent (Task 3 fn) | accent | 4.5, reported as `fg: Crust` or `fg: Text`, whichever was chosen |

- [ ] **Step 1: Write the failing tests.** `mocha_passes_all_rules` asserts that `check_contrast(&mocha)` is empty. `low_text_reported` sets `text = #45475a` on Mocha and asserts an issue with `fg == Role::Text, bg == Role::Base` and `ratio < 4.5`. `on_accent_mocha_is_crust` asserts `on_accent(&mocha).to_hex() == "#11111b"` (9.23:1 against `#cba6f7`).

- [ ] **Step 2: Run them to confirm they fail.** Run `cargo test -p ember-theme --test contrast`. Expected: FAIL, unresolved import.

- [ ] **Step 3: Implement `check_contrast` and `on_accent`** in `src/contrast.rs`, using a `const RULES: &[(Role, Role, f64)]` plus the special on-accent check.

- [ ] **Step 4: Run them to confirm they pass.** Expected: 3 passed.

- [ ] **Step 5: Commit.** `git commit -am "theme: contrast rule table and on-accent selection"` (after `git add` of the new files)

---

### Task 4: Presets, wallpaper galleries and safe loading

**Files:**
- Create: `src/presets.rs`, `src/presets/<id>.toml` × 23, `src/wallpaper.rs`, `NOTICE.md`
- Copy: the owner's 20 wallpapers into `assets/wallpapers/personal/` (git-ignored)
- Test: `tests/presets.rs`

**Interfaces:**
- Consumes: `Theme`, `ThemeError`, `check_contrast`
- Produces:
  - `pub const PRESET_IDS: [&str; 23]` in gallery order (below)
  - `pub const DEFAULT_PRESET: &str = "catppuccin-mocha";`
  - `pub fn preset(id: &str) -> Option<Theme>`; `pub fn all_presets() -> Vec<Theme>` (in `PRESET_IDS` order, files embedded with `include_str!`)
  - `pub fn load_theme_or_default(toml: &str) -> (Theme, Option<ThemeError>)`
  - `pub struct ResolvedWallpaper { pub id: String, pub path: PathBuf, pub mood: WallpaperMood, pub overlay_dim: f32 }`
  - `pub struct WallpaperResolution { pub found: Vec<ResolvedWallpaper>, pub missing: Vec<String> }`
  - `pub fn resolve_wallpapers(w: &WallpaperSettings, root: &Path) -> WallpaperResolution`. `overlay_dim` is the item's override, else `w.overlay_dim`. An item whose file doesn't exist goes in `missing` by id.

**Gallery order, `PRESET_IDS`:** `rose-pine, catppuccin-mocha, catppuccin-macchiato, tokyo-night, kanagawa, nord, everforest, rose-pine-moon, catppuccin-frappe, gruvbox-dark, dracula, one-dark, nightfox, palenight, material-ocean, ayu-mirage, monokai-pro, solarized-dark, catppuccin-latte, rose-pine-dawn, gruvbox-light, solarized-light, papercolor-light`.
Variant choices (implementer's resolution of the spec's names): Kanagawa Wave, Everforest Dark Medium, Material Ocean, Ayu Mirage, Monokai Pro (default filter), PaperColor Light.
`mood = "muted"` for the first 9 ids and for `catppuccin-latte` and `rose-pine-dawn`. All others are `vivid`. The last 5 ids use `appearance = "light"`.

**Role mapping rule for each preset:**
- Use only colors from the upstream palette, and set `meta.source` to the upstream palette URL.
- base = main editor background; mantle and crust = progressively darker backgrounds (darkest available); surface0..2 = step from base toward foreground; overlay0..2 = mid greys; text = main foreground; subtext1/subtext0 = the next two dimmer foregrounds; success/warning/danger = upstream green/yellow/red.
- Catppuccin maps 1:1 by name, with accent = mauve and accent2 = pink.
- Accent and accent2 per preset (verify against the upstream source):

| id | accent | accent2 |
|---|---|---|
| rose-pine / rose-pine-moon | iris `#c4a7e7` | rose `#ebbcba` / `#ea9a97` |
| rose-pine-dawn | iris `#907aa9` | rose `#d7827e` |
| tokyo-night | blue `#7aa2f7` | magenta `#bb9af7` |
| kanagawa | crystalBlue `#7e9cd8` | sakuraPink `#d27e99` |
| nord | nord8 `#88c0d0` | nord9 `#81a1c1` |
| everforest | green `#a7c080` | aqua `#83c092` |
| gruvbox-dark / gruvbox-light | orange `#fe8019` / `#af3a03` | aqua `#8ec07c` / `#427b58` |
| dracula | purple `#bd93f9` | pink `#ff79c6` |
| one-dark | blue `#61afef` | purple `#c678dd` |
| nightfox | blue `#719cd6` | magenta `#9d79d6` |
| palenight | purple `#c792ea` | blue `#82aaff` |
| material-ocean | teal `#80cbc4` | blue `#82aaff` |
| ayu-mirage | accent `#ffcc66` | cyan `#5ccfe6` |
| monokai-pro | yellow `#ffd866` | pink `#ff6188` |
| solarized-dark / solarized-light | blue `#268bd2` | violet `#6c71c4` |
| papercolor-light | blue `#005f87` | pink `#d70087` |

- If an upstream mapping fails a contrast rule, use the next stronger upstream color for that role. **Pinned case:** Solarized Light `text = #586e75` (base01, 4.99:1). The upstream body color `#657b83` is only 4.13:1. Nudging with `nudge_to_contrast` is a last resort, and it needs a `# nudged from #xxxxxx` comment in the file.
- **Catppuccin Mocha (exact, tested):** base `#1e1e2e`, mantle `#181825`, crust `#11111b`, surface0 `#313244`, surface1 `#45475a`, surface2 `#585b70`, overlay0 `#6c7086`, overlay1 `#7f849c`, overlay2 `#9399b2`, text `#cdd6f4`, subtext0 `#a6adc8`, subtext1 `#bac2de`, accent `#cba6f7`, accent2 `#f5c2e7`, success `#a6e3a1`, warning `#f9e2af`, danger `#f38ba8`.

**Catppuccin wallpaper gallery** (mocha, macchiato and frappé share it; latte has none). `default = "swirly-painting"`. Every path is `personal/<file>`. Copy each upload under the target name:

| upload | target file / id | mood | overlay_dim |
|---|---|---|---|
| 4d33edea-image.jpg | marine-tunnel.jpg | calm | – |
| d9b4db49-image.jpg | oversized-cat.jpg | calm | – |
| afbca566-image.jpg | whale.jpg | bright | 0.45 |
| 62296c6a-image.jpg | swirly-painting.jpg | calm | – |
| 6444c755-image.png | trippy-purple.png | calm | – |
| 6cd72796-image.png | waves.png | bright | 0.45 |
| e0a1e93d-image.png | blue-kaiju.png | intense | – |
| fe86cd64-image.webp | mountain-dusk.webp | calm | – |
| 064b2afc-image.png | cat-leaves.png | calm | – |
| fbc568bd-image.jpg | corals.jpg | bright | 0.45 |
| f8e60806-image.jpg | deer-glade.jpg | bright | 0.45 |
| 4d74029b-image.jpg | dino.jpg | bright | 0.45 |
| a0e4fdf2-image.jpg | fishing.jpg | calm | – |
| 3c564c55-image.png | fox.png | calm | – |
| 6356cd95-image.jpg | jellyfish.jpg | calm | – |
| 29d68bce-image.png | kaiju.png | intense | – |
| 95c94161-image.jpg | kitty.jpg | calm | – |
| 4b2d917f-image.jpg | koi.jpg | calm | – |
| bc9a572f-image.png | waterfall.png | calm | – |
| 0b079e00-image.jpg | dragon-fire.jpg | intense | – |

(Sources: `/mnt/user-data/uploads/<upload>`. The id is the file name without its extension.)

- [ ] **Step 1: Write the failing tests** in `tests/presets.rs`:

```rust
#[test] fn there_are_23_in_order_and_ids_match() {
    let all = all_presets();
    assert_eq!(all.len(), 23);
    for (t, id) in all.iter().zip(PRESET_IDS) { assert_eq!(t.meta.id, id); }
    assert_eq!(PRESET_IDS[0], "rose-pine");
    assert_eq!(PRESET_IDS[1], DEFAULT_PRESET);
}
#[test] fn every_preset_passes_contrast() {
    for t in all_presets() {
        let issues = check_contrast(&t.palette);
        assert!(issues.is_empty(), "{}: {issues:?}", t.meta.id);
    }
}
#[test] fn every_preset_cites_source() {
    for t in all_presets() { assert!(t.meta.source.as_deref().unwrap_or("").starts_with("https://"), "{}", t.meta.id); }
}
#[test] fn mocha_exact() { /* assert all 17 Mocha hex values listed above */ }
#[test] fn solarized_light_text_pinned() {
    assert_eq!(preset("solarized-light").unwrap().palette.get(Role::Text).to_hex(), "#586e75");
}
#[test] fn light_presets_are_last_five() {
    let all = all_presets();
    assert!(all[18..].iter().all(|t| t.meta.appearance == Appearance::Light));
    assert!(all[..18].iter().all(|t| t.meta.appearance == Appearance::Dark));
}
#[test] fn broken_user_theme_falls_back_to_mocha() {
    let (t, err) = load_theme_or_default("[meta]\nid='x'");
    assert_eq!(t.meta.id, "catppuccin-mocha");
    assert!(err.is_some());
}
#[test] fn wallpaper_paths_with_spaces_and_unicode_and_missing_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Aditya Bhole").join("वॉलपेपर");
    std::fs::create_dir_all(root.join("personal")).unwrap();
    std::fs::write(root.join("personal/koi.jpg"), b"x").unwrap();
    let mut w = preset("catppuccin-mocha").unwrap().wallpaper;
    w.items.retain(|i| i.id == "koi" || i.id == "whale");
    let r = resolve_wallpapers(&w, &root);
    assert_eq!(r.found.len(), 1);
    assert_eq!(r.found[0].overlay_dim, 0.35);
    assert_eq!(r.missing, vec!["whale".to_string()]);
}
#[test] fn bright_wallpaper_dims_more() {
    let w = preset("catppuccin-mocha").unwrap().wallpaper;
    let whale = w.items.iter().find(|i| i.id == "whale").unwrap();
    assert_eq!(whale.overlay_dim, Some(0.45));
    assert_eq!(w.default.as_deref(), Some("swirly-painting"));
}
```

- [ ] **Step 2: Run them to confirm they fail.** Run `cargo test -p ember-theme --test presets`. Expected: compile errors.

- [ ] **Step 3: Write the 23 preset TOML files and `presets.rs`.** Follow the mapping rule above. Each file starts with a comment giving its upstream source URL and license. `NOTICE.md` lists every upstream palette with its name, URL and license.

- [ ] **Step 4: Implement `wallpaper.rs` and copy the 20 images** into `assets/wallpapers/personal/` using the table. Check with `git status --short assets/` (expected: no output, because the folder is ignored).

- [ ] **Step 5: Run the tests to confirm they pass.** Run `cargo test -p ember-theme --test presets`. Expected: 9 passed. If a preset fails contrast, fix the mapping under the rule above. Don't loosen the rule table.

- [ ] **Step 6: Commit** (the images stay ignored).
```bash
git add crates/ember-theme NOTICE.md
git commit -m "theme: 23 presets in gallery order, Catppuccin wallpaper gallery, safe loading"
```

---

### Task 5: Overrides (accent diffs) and full export/import

**Files:**
- Create: `src/overrides.rs`
- Test: `tests/overrides.rs`

**Interfaces:**
- Consumes: `Theme`, `Palette`, `Role`, `check_contrast`, `ContrastIssue`
- Produces:
  - `pub struct ThemeOverride { pub base: String, pub name: Option<String>, pub patch: toml::Table }`. `patch` holds only changed leaves, with the same section and key layout as a theme file (e.g. `patch.palette.accent`, `patch.shape.radius_px`).
  - `ThemeOverride::from_toml_str(&str) -> Result<Self, ThemeError>` and `to_toml_string(&self) -> String`. In the file layout, top-level keys are `base` and `name`, and the patch lives under `[patch.*]`.
  - `ThemeOverride::apply(&self, base: &Theme) -> Result<(Theme, Vec<ContrastIssue>), ThemeError>`. It serializes `base` to a `toml::Table`, deep-merges `patch` (tables merge recursively, scalars and arrays replace), parses the result with `Theme::from_toml_str` so validation runs, sets `meta.name` if `name` is present, and returns `check_contrast` of the result.
  - `pub fn diff(base: &Theme, edited: &Theme) -> ThemeOverride` returns the minimal patch, with `base = base.meta.id`.

- [ ] **Step 1: Write the failing tests:**
  - `accent_override_changes_only_accent`: patch `palette.accent = "#89b4fa"` on Mocha. The result's accent is `#89b4fa`, and every other role equals Mocha's.
  - `override_survives_base_update`: take Mocha, change its `text` to `#cfd8f5` (a simulated upstream update), then apply the same accent override. The result has accent `#89b4fa` *and* text `#cfd8f5`.
  - `low_contrast_override_reported`: patch accent `#2a2a3a`. `apply` returns `Ok`, and the issues contain `fg == Role::Accent, bg == Role::Base`.
  - `invalid_patch_value_rejected`: patch `typography.scale_percent = 999` makes `apply` return `Err(ThemeError::OutOfRange { field: "typography.scale_percent", .. })`.
  - `diff_is_minimal`: edit Mocha's accent and `shape.radius_px = 20`. The diff's patch has exactly two leaves: `palette.accent` and `shape.radius_px`.
  - `diff_then_apply_round_trips`: for the edit above, `diff(&mocha, &edited).apply(&mocha).unwrap().0 == edited`.
  - `override_file_round_trips`: `ThemeOverride::from_toml_str(&o.to_toml_string()).unwrap() == o`.
  - `full_export_import_round_trips`: a Mocha with all sections customized → `to_toml_string` → `from_toml_str` gives an equal theme.

- [ ] **Step 2: Run them to confirm they fail.** Run `cargo test -p ember-theme --test overrides`. Expected: compile errors.

- [ ] **Step 3: Implement `overrides.rs`.** `diff` walks both themes' `toml::Table` forms recursively and keeps only the leaves that differ. `wallpaper.items` is an array, so when it differs it is kept whole.

- [ ] **Step 4: Run them to confirm they pass.** Expected: 8 passed.

- [ ] **Step 5: Commit.** `git add crates/ember-theme && git commit -m "theme: layered overrides, minimal diff, export/import round-trip"`

---

### Task 6: Auto from wallpaper

**Files:**
- Create: `src/auto.rs`
- Test: `tests/auto.rs`

**Interfaces:**
- Consumes: `Rgb`, `to_oklab`, `from_oklab`, `nudge_to_contrast`, `Palette`, `Role`, `check_contrast`, `Theme`, `Appearance`, `WallpaperItem`
- Produces:
  - `pub fn extract_palette(pixels: &[Rgb], hint: Option<Appearance>) -> (Palette, Appearance)`
  - `pub fn auto_theme_from_image(path: &Path) -> Result<Theme, AutoError>` decodes the image, downscales so the longest side is at most 128 px (`image::imageops::thumbnail`), and calls `extract_palette`. It returns a Theme with `meta.id = "auto"`, `meta.name = "Auto (from wallpaper)"`, default sections, and one wallpaper item (id `"auto"`, path = the given path) set as default.
  - `pub enum AutoError { Decode(String), Empty }`

**Algorithm (pinned; the signature doesn't determine it).** Work in OKLCh, derived from OKLab: C = √(a²+b²), h = atan2(b, a).
1. Run k-means with k = 8 in OKLab. Use k-means++ initialization with a xorshift32 seeded at `0x9E3779B9`, run at most 20 iterations, and drop empty clusters. With fewer distinct colors than k, use the distinct colors as the clusters.
2. Appearance is the `hint` if given. Otherwise it's dark when the pixel-weighted median L is below 0.6.
3. Neutrals use the hue of the largest cluster, with chroma capped at 0.04. Set L by appearance (dark / light):
   - base 0.18 / 0.96; mantle base−0.02; crust base−0.04
   - surface0/1/2: base ±0.06 / ±0.10 / ±0.14 (+ for dark, − for light)
   - overlay0/1/2: base ±0.22 / ±0.27 / ±0.32
   - text 0.90 / 0.35 (chroma 0.02); subtext1 0.82 / 0.43; subtext0 0.74 / 0.50
4. Accent comes from the cluster maximizing C × √(share). Set L to 0.75 (dark) or 0.50 (light) and chroma to min(C, 0.15). If the best C is below 0.03 (a monochrome image), use hue 300° with chroma 0.10.
5. accent2 is the next cluster by the same score whose hue differs from accent by at least 30°. If there's none, use accent's hue + 40°, at the same L and chroma.
6. success, warning and danger use hues 145°, 85° and 25°, at accent's L with chroma 0.12.
7. For each failing contrast rule, replace fg with `nudge_to_contrast(fg, bg, min)`. For a failing on-accent rule, nudge accent away from the chosen label color. Repeat until `check_contrast` is empty (at most 5 passes).

- [ ] **Step 1: Write the failing tests.** Generate the images in code.
  - `monochrome_still_passes`: 64 pixels of `#808080` gives an empty `check_contrast`.
  - `tiny_two_color_image_no_panic`: pixels `[#000000, #ffffff, #000000, #ffffff]` give an empty `check_contrast`.
  - `dark_navy_pink_picks_pink_accent`: 70 % `#1a1b3a` and 30 % `#f5a3c7` give Dark, and accent's OKLCh hue is within 30° of `#f5a3c7`'s hue.
  - `light_image_is_light`: 90 % `#f4efe6` and 10 % `#6b8f71` give Light.
  - `deterministic`: the same input twice gives identical palettes.
  - `hint_overrides_detection`: the light image with `Some(Appearance::Dark)` gives Dark, and still passes contrast.
  - `from_file_png`: write a 300×200 PNG to a tempdir with `image::RgbImage`. `auto_theme_from_image` returns `meta.id == "auto"`, the wallpaper default is `"auto"`, and contrast is clean.
  - `undecodable_file_errors`: a file containing `b"not an image"` returns `Err(AutoError::Decode(_))`.

- [ ] **Step 2: Run them to confirm they fail.** Run `cargo test -p ember-theme --test auto`. Expected: compile errors.

- [ ] **Step 3: Implement `auto.rs`** using the algorithm above.

- [ ] **Step 4: Run them to confirm they pass.** Expected: 8 passed.

- [ ] **Step 5: Commit.** `git add crates/ember-theme && git commit -m "theme: auto palette from wallpaper (OKLab k-means, contrast-enforced)"`

---

### Task 7: CSS variable export and preview page

**Files:**
- Create: `src/css.rs`, `examples/preview.rs`
- Test: `tests/css.rs`

**Interfaces:**
- Consumes: `Theme`, `Role`, `on_accent`, `check_contrast`, `all_presets`
- Produces: `pub fn to_css_vars(theme: &Theme) -> String` returns a `:root { … }` block with one `name: value;` per line. **Plan #2 (UI shell) depends on these exact variable names:**
  - `--ember-<role>: #hex;` and `--ember-<role>-rgb: R G B;` for all 17 role keys
  - `--ember-on-accent: #hex;`
  - `--ember-font-ui`, `--ember-font-mono` (quoted family, then a generic fallback: `'Inter', system-ui, sans-serif` / `'JetBrains Mono', ui-monospace, monospace`)
  - `--ember-scale: <scale_percent/100>;`, `--ember-density: compact|cozy|comfortable;`, `--ember-heading-weight`, `--ember-body-weight`, `--ember-num-tracking: <em>em;`
  - `--ember-radius`, `--ember-radius-card`, `--ember-radius-button`, `--ember-radius-input`, in px; each override falls back to `radius_px`
  - `--ember-border-width: <n>px;`, `--ember-border-color: var(--ember-<border_role>);`, `--ember-card-opacity`, `--ember-blur: <n>px;`, `--ember-shadow-depth`, `--ember-card-style`
  - `--ember-dur: <round(220/speed)>ms;`, or `0ms` when speed is 0. `--ember-ease`: spring = `cubic-bezier(0.34, 1.56, 0.64, 1)`, ease_out = `cubic-bezier(0.22, 1, 0.36, 1)`, linear = `linear`.
  - `--ember-page-transitions`, `--ember-number-tween`, `--ember-hover-micro`, each `1` or `0`
  - `--ember-rail-width: <n>px;`, `--ember-overview-columns`, `--ember-show-graphs`, `--ember-compact`, each `1` or `0`
  - `--ember-overlay-dim`, `--ember-backdrop-blur: <n>px;`, `--ember-parallax` (multiplied by 0 when speed is 0)

- [ ] **Step 1: Write the failing tests.** For Mocha's CSS:
  - It contains `--ember-base: #1e1e2e;`, `--ember-surface0-rgb: 49 50 68;` and `--ember-on-accent: #11111b;`.
  - It contains `--ember-radius-card: 14px;` (the fallback) and, by default, `--ember-dur: 220ms;`.
  - With `motion.speed = 2.0`: `--ember-dur: 110ms;`. With `0.0`: `--ember-dur: 0ms;` and `--ember-parallax: 0;`.
  - With `shape.radius_button_px = Some(6)`: `--ember-radius-button: 6px;` while card stays `14px`.
  - Every one of the 23 presets yields CSS with exactly 17 `-rgb:` lines.

- [ ] **Step 2: Run them to confirm they fail.** Run `cargo test -p ember-theme --test css`. Expected: compile errors.

- [ ] **Step 3: Implement `to_css_vars`.** Then write `examples/preview.rs`. It takes an output path argument (default `out/preview.html`) and writes one self-contained HTML page. Each preset gets a `<section class="theme" style="…vars…">` showing its name, swatches for all 17 roles, a sample card (title, body text, subtext, accent button using `--ember-on-accent`), and a badge that says "AA ✓" or lists any contrast issues. For presets with a gallery, the card's backdrop is the default wallpaper's relative path, with `--ember-overlay-dim` applied as a dark overlay. Sections appear in `PRESET_IDS` order.

- [ ] **Step 4: Run the tests and the example.**
  - `cargo test -p ember-theme`. Expected: every test in all 7 files passes.
  - `cargo run -p ember-theme --example preview -- out/preview.html && grep -c '<section class="theme"' out/preview.html`. Expected: `23`.

- [ ] **Step 5: Commit.** `git add crates/ember-theme && git commit -m "theme: CSS variable export and preset preview page"`

- [ ] **Step 6: Hand the preview to the owner.** Send `out/preview.html` so he can check the look of all 23 presets before plan #2 starts.
