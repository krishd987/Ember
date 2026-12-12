//! Theme schema: every customisable setting, TOML I/O and validation.

use crate::palette::{Palette, PaletteError, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ThemeError {
    #[error("theme file could not be read: {0}")]
    Parse(String),
    #[error("{field}: \"{value}\" is not a valid color (use #rrggbb)")]
    InvalidColor { field: String, value: String },
    #[error("palette.{0}: this color role is missing")]
    MissingRole(String),
    #[error("palette.{0}: unknown color role")]
    UnknownRole(String),
    #[error("{field}: {value} is out of range (allowed {min} to {max})")]
    OutOfRange { field: String, value: String, min: String, max: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    #[default]
    Muted,
    Vivid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Compact,
    #[default]
    Cozy,
    Comfortable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CardStyle {
    #[default]
    Flat,
    Gradient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Spring,
    Linear,
    EaseOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMode {
    #[default]
    Fixed,
    ShuffleOnLaunch,
    Cycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMood {
    #[default]
    Calm,
    Bright,
    Intense,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub id: String,
    pub name: String,
    pub appearance: Appearance,
    #[serde(default)]
    pub mood: Mood,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Typography {
    pub ui_font: String,
    pub mono_font: String,
    pub scale_percent: u16,
    pub density: Density,
    pub heading_weight: u16,
    pub body_weight: u16,
    pub numeric_letter_spacing_em: f64,
}

impl Default for Typography {
    fn default() -> Self {
        Typography {
            ui_font: "Inter".into(),
            mono_font: "JetBrains Mono".into(),
            scale_percent: 100,
            density: Density::Cozy,
            heading_weight: 600,
            body_weight: 400,
            numeric_letter_spacing_em: -0.02,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shape {
    pub radius_px: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius_card_px: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius_button_px: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius_input_px: Option<u8>,
    pub border_width_px: u8,
    pub border_role: Role,
    pub card_opacity: f64,
    pub blur_px: u8,
    pub shadow_depth: u8,
    pub card_style: CardStyle,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            radius_px: 14,
            radius_card_px: None,
            radius_button_px: None,
            radius_input_px: None,
            border_width_px: 1,
            border_role: Role::Surface1,
            card_opacity: 0.72,
            blur_px: 24,
            shadow_depth: 1,
            card_style: CardStyle::Flat,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Motion {
    pub speed: f64,
    pub page_transitions: bool,
    pub number_tween: bool,
    pub hover_micro: bool,
    pub easing: Easing,
}

impl Default for Motion {
    fn default() -> Self {
        Motion { speed: 1.0, page_transitions: true, number_tween: true, hover_micro: true, easing: Easing::Spring }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Layout {
    pub rail_collapsed: bool,
    pub rail_width_px: u16,
    pub overview_columns: u8,
    pub show_graphs: bool,
    pub compact: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout { rail_collapsed: false, rail_width_px: 220, overview_columns: 3, show_graphs: true, compact: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallpaperItem {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub mood: WallpaperMood,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay_dim: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WallpaperSettings {
    pub mode: WallpaperMode,
    pub cycle_minutes: u16,
    pub overlay_dim: f64,
    pub backdrop_blur_px: u8,
    pub parallax: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    pub items: Vec<WallpaperItem>,
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        WallpaperSettings {
            mode: WallpaperMode::Fixed,
            cycle_minutes: 30,
            overlay_dim: 0.35,
            backdrop_blur_px: 32,
            parallax: 0.4,
            default: None,
            items: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Theme {
    pub meta: Meta,
    pub palette: Palette,
    pub typography: Typography,
    pub shape: Shape,
    pub motion: Motion,
    pub layout: Layout,
    pub wallpaper: WallpaperSettings,
}

/// Parse shape with the palette kept raw, so palette errors can name their key.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTheme {
    meta: Meta,
    palette: BTreeMap<String, toml::Value>,
    #[serde(default)]
    typography: Typography,
    #[serde(default)]
    shape: Shape,
    #[serde(default)]
    motion: Motion,
    #[serde(default)]
    layout: Layout,
    #[serde(default)]
    wallpaper: WallpaperSettings,
}

fn range<T: PartialOrd + ToString>(field: &str, v: T, min: T, max: T) -> Result<(), ThemeError> {
    if v < min || v > max {
        return Err(ThemeError::OutOfRange {
            field: field.into(),
            value: v.to_string(),
            min: min.to_string(),
            max: max.to_string(),
        });
    }
    Ok(())
}

fn weight(field: &str, v: u16) -> Result<(), ThemeError> {
    range(field, v, 100, 900)?;
    if v % 100 != 0 {
        return Err(ThemeError::OutOfRange {
            field: field.into(),
            value: format!("{v} (must be a multiple of 100)"),
            min: "100".into(),
            max: "900".into(),
        });
    }
    Ok(())
}

fn non_empty(field: &str, v: &str) -> Result<(), ThemeError> {
    if v.trim().is_empty() {
        return Err(ThemeError::Parse(format!("{field} must not be empty")));
    }
    Ok(())
}

impl Theme {
    pub fn from_toml_str(s: &str) -> Result<Theme, ThemeError> {
        let raw: RawTheme = toml::from_str(s).map_err(|e| ThemeError::Parse(e.to_string()))?;
        let pairs: BTreeMap<String, String> = raw
            .palette
            .into_iter()
            .map(|(k, v)| {
                let s = match v {
                    toml::Value::String(s) => s,
                    other => other.to_string(),
                };
                (k, s)
            })
            .collect();
        let palette = Palette::from_pairs(&pairs).map_err(|e| match e {
            PaletteError::Unknown(k) => ThemeError::UnknownRole(k),
            PaletteError::Missing(k) => ThemeError::MissingRole(k),
            PaletteError::BadColor { key, value } => {
                ThemeError::InvalidColor { field: format!("palette.{key}"), value }
            }
        })?;
        let t = Theme {
            meta: raw.meta,
            palette,
            typography: raw.typography,
            shape: raw.shape,
            motion: raw.motion,
            layout: raw.layout,
            wallpaper: raw.wallpaper,
        };
        t.validate()?;
        Ok(t)
    }

    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("theme serializes")
    }

    /// Walk every range rule; the first failure names its field.
    pub fn validate(&self) -> Result<(), ThemeError> {
        non_empty("meta.id", &self.meta.id)?;
        non_empty("meta.name", &self.meta.name)?;

        let t = &self.typography;
        non_empty("typography.ui_font", &t.ui_font)?;
        non_empty("typography.mono_font", &t.mono_font)?;
        range("typography.scale_percent", t.scale_percent, 75, 150)?;
        weight("typography.heading_weight", t.heading_weight)?;
        weight("typography.body_weight", t.body_weight)?;
        range("typography.numeric_letter_spacing_em", t.numeric_letter_spacing_em, -0.1, 0.2)?;

        let s = &self.shape;
        range("shape.radius_px", s.radius_px, 0, 32)?;
        for (f, v) in [
            ("shape.radius_card_px", s.radius_card_px),
            ("shape.radius_button_px", s.radius_button_px),
            ("shape.radius_input_px", s.radius_input_px),
        ] {
            if let Some(v) = v {
                range(f, v, 0, 32)?;
            }
        }
        range("shape.border_width_px", s.border_width_px, 0, 4)?;
        range("shape.card_opacity", s.card_opacity, 0.0, 1.0)?;
        range("shape.blur_px", s.blur_px, 0, 64)?;
        range("shape.shadow_depth", s.shadow_depth, 0, 3)?;

        range("motion.speed", self.motion.speed, 0.0, 2.0)?;

        range("layout.rail_width_px", self.layout.rail_width_px, 160, 320)?;
        range("layout.overview_columns", self.layout.overview_columns, 2, 4)?;

        let w = &self.wallpaper;
        range("wallpaper.cycle_minutes", w.cycle_minutes, 1, 1440)?;
        range("wallpaper.overlay_dim", w.overlay_dim, 0.0, 0.9)?;
        range("wallpaper.backdrop_blur_px", w.backdrop_blur_px, 0, 96)?;
        range("wallpaper.parallax", w.parallax, 0.0, 1.0)?;
        for (i, item) in w.items.iter().enumerate() {
            non_empty(&format!("wallpaper.items[{i}].id"), &item.id)?;
            non_empty(&format!("wallpaper.items[{i}].path"), &item.path)?;
            if let Some(d) = item.overlay_dim {
                range(&format!("wallpaper.items[{i}].overlay_dim"), d, 0.0, 0.9)?;
            }
        }
        if let Some(d) = &w.default {
            if !w.items.iter().any(|i| &i.id == d) {
                return Err(ThemeError::Parse(format!(
                    "wallpaper.default: \"{d}\" does not match any wallpaper item id"
                )));
            }
        }
        Ok(())
    }
}
