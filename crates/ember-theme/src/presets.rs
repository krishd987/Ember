//! The 23 built-in themes, embedded at compile time.

use crate::theme::{Theme, ThemeError};

/// Gallery order: muted presets lead, light presets close the list.
pub const PRESET_IDS: [&str; 23] = [
    "rose-pine",
    "catppuccin-mocha",
    "catppuccin-macchiato",
    "tokyo-night",
    "kanagawa",
    "nord",
    "everforest",
    "rose-pine-moon",
    "catppuccin-frappe",
    "gruvbox-dark",
    "dracula",
    "one-dark",
    "nightfox",
    "palenight",
    "material-ocean",
    "ayu-mirage",
    "monokai-pro",
    "solarized-dark",
    "catppuccin-latte",
    "rose-pine-dawn",
    "gruvbox-light",
    "solarized-light",
    "papercolor-light",
];

/// First-run theme.
pub const DEFAULT_PRESET: &str = "catppuccin-mocha";

const SOURCES: [(&str, &str); 23] = [
    ("rose-pine", include_str!("presets/rose-pine.toml")),
    ("catppuccin-mocha", include_str!("presets/catppuccin-mocha.toml")),
    ("catppuccin-macchiato", include_str!("presets/catppuccin-macchiato.toml")),
    ("tokyo-night", include_str!("presets/tokyo-night.toml")),
    ("kanagawa", include_str!("presets/kanagawa.toml")),
    ("nord", include_str!("presets/nord.toml")),
    ("everforest", include_str!("presets/everforest.toml")),
    ("rose-pine-moon", include_str!("presets/rose-pine-moon.toml")),
    ("catppuccin-frappe", include_str!("presets/catppuccin-frappe.toml")),
    ("gruvbox-dark", include_str!("presets/gruvbox-dark.toml")),
    ("dracula", include_str!("presets/dracula.toml")),
    ("one-dark", include_str!("presets/one-dark.toml")),
    ("nightfox", include_str!("presets/nightfox.toml")),
    ("palenight", include_str!("presets/palenight.toml")),
    ("material-ocean", include_str!("presets/material-ocean.toml")),
    ("ayu-mirage", include_str!("presets/ayu-mirage.toml")),
    ("monokai-pro", include_str!("presets/monokai-pro.toml")),
    ("solarized-dark", include_str!("presets/solarized-dark.toml")),
    ("catppuccin-latte", include_str!("presets/catppuccin-latte.toml")),
    ("rose-pine-dawn", include_str!("presets/rose-pine-dawn.toml")),
    ("gruvbox-light", include_str!("presets/gruvbox-light.toml")),
    ("solarized-light", include_str!("presets/solarized-light.toml")),
    ("papercolor-light", include_str!("presets/papercolor-light.toml")),
];

/// A built-in theme by id.
pub fn preset(id: &str) -> Option<Theme> {
    SOURCES.iter().find(|(i, _)| *i == id).map(|(_, s)| {
        Theme::from_toml_str(s).unwrap_or_else(|e| panic!("built-in preset {id} is invalid: {e}"))
    })
}

/// Every built-in theme in gallery order.
pub fn all_presets() -> Vec<Theme> {
    PRESET_IDS.iter().map(|id| preset(id).expect("listed preset exists")).collect()
}

/// Parse a user theme; on any error fall back to the default preset and report why.
pub fn load_theme_or_default(toml: &str) -> (Theme, Option<ThemeError>) {
    match Theme::from_toml_str(toml) {
        Ok(t) => (t, None),
        Err(e) => (preset(DEFAULT_PRESET).expect("default preset exists"), Some(e)),
    }
}
