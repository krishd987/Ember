use ember_theme::overrides::*;
use ember_theme::palette::Role;
use ember_theme::presets::preset;
use ember_theme::theme::*;

fn mocha() -> Theme { preset("catppuccin-mocha").unwrap() }
fn accent_patch(hex: &str) -> ThemeOverride {
    ThemeOverride::from_toml_str(&format!("base = \"catppuccin-mocha\"\n[patch.palette]\naccent = \"{hex}\"\n")).unwrap()
}
fn leaves(t: &toml::Table) -> usize {
    t.values().map(|v| match v { toml::Value::Table(x) => leaves(x), _ => 1 }).sum()
}

#[test] fn accent_override_changes_only_accent() {
    let (t, _) = accent_patch("#89b4fa").apply(&mocha()).unwrap();
    assert_eq!(t.palette.get(Role::Accent).to_hex(), "#89b4fa");
    for r in Role::ALL { if r != Role::Accent { assert_eq!(t.palette.get(r), mocha().palette.get(r)); } }
}
#[test] fn override_survives_base_update() {
    let mut base = mocha(); base.palette.set(Role::Text, "#cfd8f5".parse().unwrap());
    let (t, _) = accent_patch("#89b4fa").apply(&base).unwrap();
    assert_eq!(t.palette.get(Role::Accent).to_hex(), "#89b4fa");
    assert_eq!(t.palette.get(Role::Text).to_hex(), "#cfd8f5");
}
#[test] fn low_contrast_override_reported() {
    let (_, issues) = accent_patch("#2a2a3a").apply(&mocha()).unwrap();
    assert!(issues.iter().any(|i| i.fg == Role::Accent && i.bg == Role::Base));
}
#[test] fn invalid_patch_value_rejected() {
    let o = ThemeOverride::from_toml_str("base = \"catppuccin-mocha\"\n[patch.typography]\nscale_percent = 999\n").unwrap();
    assert!(matches!(o.apply(&mocha()), Err(ThemeError::OutOfRange { field, .. }) if field == "typography.scale_percent"));
}
fn edited() -> Theme {
    let mut e = mocha(); e.palette.set(Role::Accent, "#89b4fa".parse().unwrap()); e.shape.radius_px = 20; e
}
#[test] fn diff_is_minimal() {
    let d = diff(&mocha(), &edited());
    assert_eq!(leaves(&d.patch), 2);
    assert!(d.patch["palette"].as_table().unwrap().contains_key("accent"));
    assert!(d.patch["shape"].as_table().unwrap().contains_key("radius_px"));
    assert_eq!(d.base, "catppuccin-mocha");
}
#[test] fn diff_then_apply_round_trips() {
    assert_eq!(diff(&mocha(), &edited()).apply(&mocha()).unwrap().0, edited());
}
#[test] fn override_file_round_trips() {
    let mut o = diff(&mocha(), &edited()); o.name = Some("My Mocha".into());
    assert_eq!(ThemeOverride::from_toml_str(&o.to_toml_string()).unwrap(), o);
    assert_eq!(o.apply(&mocha()).unwrap().0.meta.name, "My Mocha");
}
#[test] fn full_export_import_round_trips() {
    let mut t = mocha();
    t.typography.scale_percent = 110; t.typography.density = Density::Compact; t.typography.ui_font = "Noto Sans JP".into();
    t.shape.radius_card_px = Some(20); t.shape.card_style = CardStyle::Gradient; t.shape.card_opacity = 0.6;
    t.motion.speed = 1.5; t.motion.easing = Easing::EaseOut; t.motion.hover_micro = false;
    t.layout.rail_collapsed = true; t.layout.overview_columns = 4;
    t.wallpaper.mode = WallpaperMode::Cycle; t.wallpaper.cycle_minutes = 10;
    assert_eq!(Theme::from_toml_str(&t.to_toml_string()).unwrap(), t);
}
