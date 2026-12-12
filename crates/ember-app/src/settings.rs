//! Persistent user settings (settings.json in the app config folder).

use ember_hw::aura::{AuraState, PowerZones};
use ember_hw::curve::FanCurve;
use ember_hw::{Fan, PerfMode};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A preset id, or "auto".
    pub theme_id: String,
    /// Image the auto theme was built from.
    pub auto_source: Option<String>,
    /// Per-theme tweaks, stored as override TOML (see ember_theme::overrides).
    pub overrides: BTreeMap<String, String>,
    /// Wallpaper picked by the user; None = the theme's default.
    pub wallpaper: Option<String>,
    pub mode: PerfMode,
    #[serde(serialize_with = "ser_curves", deserialize_with = "de_curves")]
    pub curves: HashMap<(PerfMode, Fan), FanCurve>,
    pub aura: AuraState,
    pub zones: PowerZones,
    /// Use the simulated laptop instead of real hardware.
    pub demo: bool,
    /// Colours painted on individual keys.
    pub per_key: PerKey,
}

/// Per-key lighting: when enabled it replaces the effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PerKey {
    pub enabled: bool,
    /// Colour for every key that hasn't been painted.
    pub base: ember_hw::aura::Color,
    /// Painted keys, by key id.
    pub keys: BTreeMap<String, ember_hw::aura::Color>,
}

impl Default for PerKey {
    fn default() -> Self {
        PerKey { enabled: false, base: ember_hw::aura::Color { r: 203, g: 166, b: 247 }, keys: BTreeMap::new() }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme_id: ember_theme::presets::DEFAULT_PRESET.into(),
            auto_source: None,
            overrides: BTreeMap::new(),
            wallpaper: None,
            mode: PerfMode::Balanced,
            curves: HashMap::new(),
            aura: AuraState::default(),
            zones: PowerZones::default(),
            demo: false,
            per_key: PerKey::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CurveEntry {
    mode: PerfMode,
    fan: Fan,
    curve: FanCurve,
}

fn ser_curves<S: Serializer>(m: &HashMap<(PerfMode, Fan), FanCurve>, s: S) -> Result<S::Ok, S::Error> {
    let v: Vec<CurveEntry> = m.iter().map(|((mode, fan), c)| CurveEntry { mode: *mode, fan: *fan, curve: c.clone() }).collect();
    v.serialize(s)
}

fn de_curves<'de, D: Deserializer<'de>>(d: D) -> Result<HashMap<(PerfMode, Fan), FanCurve>, D::Error> {
    let v = Vec::<CurveEntry>::deserialize(d)?;
    Ok(v.into_iter().map(|e| ((e.mode, e.fan), e.curve)).collect())
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Write atomically (temp file + rename) so a crash never leaves half a file.
    pub fn save(&self, dir: &Path) {
        let Ok(text) = serde_json::to_string_pretty(self) else { return };
        let tmp = dir.join("settings.json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, dir.join("settings.json"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ember_hw::aura::Color;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ember-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn key_colours_survive_a_restart() {
        let d = dir("keys");
        let mut s = Settings::default();
        s.per_key.enabled = true;
        s.per_key.base = Color { r: 1, g: 2, b: 3 };
        s.per_key.keys.insert("esc".into(), Color { r: 255, g: 0, b: 0 });
        s.per_key.keys.insert("w".into(), Color { r: 0, g: 255, b: 0 });
        s.save(&d);
        let back = Settings::load(&d);
        assert!(back.per_key.enabled);
        assert_eq!(back.per_key.base, Color { r: 1, g: 2, b: 3 });
        assert_eq!(back.per_key.keys.get("esc"), Some(&Color { r: 255, g: 0, b: 0 }));
        assert_eq!(back.per_key.keys.len(), 2);
    }

    #[test]
    fn settings_from_version_0_1_still_load() {
        let d = dir("old");
        std::fs::write(d.join("settings.json"), r#"{"theme_id":"nord","mode":"turbo","demo":true}"#).unwrap();
        let s = Settings::load(&d);
        assert_eq!(s.theme_id, "nord");
        assert_eq!(s.mode, PerfMode::Turbo);
        assert!(!s.per_key.enabled);
        assert!(s.per_key.keys.is_empty());
    }
}
