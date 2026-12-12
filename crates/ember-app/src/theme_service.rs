//! Resolves the active theme (preset or auto, plus user tweaks) and its wallpapers.

use crate::settings::Settings;
use crate::Paths;
use ember_theme::auto::auto_theme_from_image;
use ember_theme::contrast::check_contrast;
use ember_theme::css::css_declarations;
use ember_theme::overrides::ThemeOverride;
use ember_theme::palette::Role;
use ember_theme::presets::{all_presets, preset, DEFAULT_PRESET};
use ember_theme::theme::{Theme, WallpaperMood};
use ember_theme::wallpaper::resolve_wallpapers;
use serde::Serialize;
use std::path::{Path, PathBuf};

const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

#[derive(Serialize)]
pub struct ThemeCard {
    pub id: String,
    pub name: String,
    pub appearance: String,
    pub mood: String,
    /// base, surface0, text, accent, accent2
    pub swatch: Vec<String>,
    pub customized: bool,
}

#[derive(Serialize, Clone)]
pub struct Wallpaper {
    pub id: String,
    pub path: String,
    pub mood: WallpaperMood,
    pub overlay_dim: f64,
    /// Part of this theme's curated gallery (vs. the user's general library).
    pub in_gallery: bool,
}

#[derive(Serialize)]
pub struct Issue {
    pub fg: String,
    pub bg: String,
    pub ratio: f64,
    pub min: f64,
}

#[derive(Serialize)]
pub struct ThemePayload {
    pub id: String,
    pub css: String,
    pub theme: serde_json::Value,
    pub issues: Vec<Issue>,
    pub wallpapers: Vec<Wallpaper>,
    pub wallpaper: Option<Wallpaper>,
    /// Shown when the saved theme couldn't be used.
    pub notice: Option<String>,
    pub customized: bool,
}

fn mood_str<T: std::fmt::Debug>(m: T) -> String {
    format!("{m:?}").to_lowercase()
}

pub fn list(s: &Settings) -> Vec<ThemeCard> {
    all_presets()
        .into_iter()
        .map(|t| {
            let p = &t.palette;
            ThemeCard {
                customized: s.overrides.contains_key(&t.meta.id),
                id: t.meta.id,
                name: t.meta.name,
                appearance: mood_str(t.meta.appearance),
                mood: mood_str(t.meta.mood),
                swatch: [Role::Base, Role::Surface0, Role::Text, Role::Accent, Role::Accent2]
                    .iter()
                    .map(|r| p.get(*r).to_hex())
                    .collect(),
            }
        })
        .collect()
}

/// The base theme before user tweaks, plus a notice if we had to fall back.
fn base_theme(s: &Settings) -> (Theme, Option<String>) {
    if s.theme_id == "auto" {
        if let Some(src) = &s.auto_source {
            match auto_theme_from_image(Path::new(src)) {
                Ok(t) => return (t, None),
                Err(e) => {
                    return (
                        preset(DEFAULT_PRESET).unwrap(),
                        Some(format!("Couldn't build the auto theme ({e}). Showing Catppuccin Mocha.")),
                    )
                }
            }
        }
    }
    match preset(&s.theme_id) {
        Some(t) => (t, None),
        None => (preset(DEFAULT_PRESET).unwrap(), Some("Saved theme not found. Showing Catppuccin Mocha.".into())),
    }
}

pub fn resolved(s: &Settings) -> (Theme, Option<String>, bool) {
    let (base, mut notice) = base_theme(s);
    if let Some(text) = s.overrides.get(&base.meta.id) {
        match ThemeOverride::from_toml_str(text).and_then(|o| o.apply(&base)) {
            Ok((t, _)) => return (t, notice, true),
            Err(e) => notice = Some(format!("Your tweaks to this theme couldn't be applied ({e}).")),
        }
    }
    (base, notice, false)
}

fn library(paths: &Paths) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u8) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() && depth < 3 {
                walk(&p, out, depth + 1);
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| IMAGE_EXT.contains(&e.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(&paths.wallpapers, &mut out, 0);
    out
}

pub fn wallpapers(t: &Theme, paths: &Paths) -> Vec<Wallpaper> {
    let r = resolve_wallpapers(&t.wallpaper, &paths.wallpapers);
    let mut out: Vec<Wallpaper> = r
        .found
        .iter()
        .map(|w| Wallpaper {
            id: w.id.clone(),
            path: w.path.to_string_lossy().into_owned(),
            mood: w.mood,
            overlay_dim: w.overlay_dim,
            in_gallery: true,
        })
        .collect();
    for p in library(paths) {
        let path = p.to_string_lossy().into_owned();
        if out.iter().any(|w| w.path == path) {
            continue;
        }
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("wallpaper").to_string();
        let mut id = stem.clone();
        let mut n = 2;
        while out.iter().any(|w| w.id == id) {
            id = format!("{stem}-{n}");
            n += 1;
        }
        out.push(Wallpaper {
            id,
            path,
            mood: WallpaperMood::Calm,
            overlay_dim: t.wallpaper.overlay_dim,
            in_gallery: false,
        });
    }
    out
}

pub fn wallpaper_path(s: &Settings, paths: &Paths, id: &str) -> Option<PathBuf> {
    let (t, _, _) = resolved(s);
    wallpapers(&t, paths).into_iter().find(|w| w.id == id).map(|w| PathBuf::from(w.path))
}

pub fn active(s: &Settings, paths: &Paths) -> ThemePayload {
    let (t, notice, customized) = resolved(s);
    let walls = wallpapers(&t, paths);
    let chosen = s
        .wallpaper
        .as_ref()
        .and_then(|id| walls.iter().find(|w| &w.id == id))
        .or_else(|| t.wallpaper.default.as_ref().and_then(|d| walls.iter().find(|w| &w.id == d)))
        .or_else(|| walls.iter().find(|w| w.in_gallery))
        .or_else(|| walls.first())
        .cloned();
    ThemePayload {
        id: t.meta.id.clone(),
        css: css_declarations(&t),
        theme: serde_json::to_value(&t).unwrap_or(serde_json::Value::Null),
        issues: check_contrast(&t.palette)
            .into_iter()
            .map(|i| Issue { fg: i.fg.key().into(), bg: i.bg.key().into(), ratio: i.ratio, min: i.min })
            .collect(),
        wallpapers: walls,
        wallpaper: chosen,
        notice,
        customized,
    }
}

fn merge(into: &mut toml::Table, patch: toml::Table) {
    for (k, v) in patch {
        match (into.get_mut(&k), v) {
            (Some(toml::Value::Table(dst)), toml::Value::Table(src)) => merge(dst, src),
            (_, v) => {
                into.insert(k, v);
            }
        }
    }
}

/// Merge a JSON patch (theme-file layout) into the active theme's override.
pub fn update(s: &mut Settings, patch: serde_json::Value) -> Result<(), String> {
    let patch = match toml::Value::try_from(&patch).map_err(|e| e.to_string())? {
        toml::Value::Table(t) => t,
        _ => return Err("a theme change must be an object".into()),
    };
    let (base, _) = base_theme(s);
    let id = base.meta.id.clone();
    let mut ov = s
        .overrides
        .get(&id)
        .and_then(|t| ThemeOverride::from_toml_str(t).ok())
        .unwrap_or(ThemeOverride { base: id.clone(), name: None, patch: toml::Table::new() });
    merge(&mut ov.patch, patch);
    // Validate before saving: a bad value is reported, never stored.
    ov.apply(&base).map_err(|e| e.to_string())?;
    s.overrides.insert(id, ov.to_toml_string());
    Ok(())
}

/// Copy dropped image files into the wallpaper library.
pub fn import(paths: &Paths, files: &[String]) -> Result<usize, String> {
    let dest = paths.wallpapers.join("library");
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let mut n = 0;
    for f in files {
        let p = Path::new(f);
        let ok = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| IMAGE_EXT.contains(&e.to_ascii_lowercase().as_str()))
            .unwrap_or(false);
        if !ok || !p.is_file() {
            continue;
        }
        if let Some(name) = p.file_name() {
            std::fs::copy(p, dest.join(name)).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    if n == 0 {
        Err("none of those files are images Ember can use (png, jpg, webp, gif, bmp)".into())
    } else {
        Ok(n)
    }
}
