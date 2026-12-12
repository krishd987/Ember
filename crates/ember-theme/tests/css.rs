use ember_theme::css::to_css_vars;
use ember_theme::presets::{all_presets, preset};

fn mocha() -> ember_theme::theme::Theme { preset("catppuccin-mocha").unwrap() }

#[test] fn mocha_core_vars() {
    let c = to_css_vars(&mocha());
    for want in ["--ember-base: #1e1e2e;", "--ember-surface0-rgb: 49 50 68;", "--ember-on-accent: #11111b;",
                 "--ember-radius-card: 14px;", "--ember-dur: 220ms;"] {
        assert!(c.contains(want), "missing {want}\n{c}");
    }
    assert!(c.trim_start().starts_with(":root {"));
}
#[test] fn speed_scales_duration() {
    let mut t = mocha(); t.motion.speed = 2.0;
    assert!(to_css_vars(&t).contains("--ember-dur: 110ms;"));
    t.motion.speed = 0.0;
    let c = to_css_vars(&t);
    assert!(c.contains("--ember-dur: 0ms;") && c.contains("--ember-parallax: 0;"), "{c}");
}
#[test] fn per_component_radius() {
    let mut t = mocha(); t.shape.radius_button_px = Some(6);
    let c = to_css_vars(&t);
    assert!(c.contains("--ember-radius-button: 6px;") && c.contains("--ember-radius-card: 14px;"));
}
#[test] fn every_preset_has_17_rgb_lines() {
    for t in all_presets() { assert_eq!(to_css_vars(&t).matches("-rgb:").count(), 17, "{}", t.meta.id); }
}
