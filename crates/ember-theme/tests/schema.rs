use ember_theme::palette::Role;
use ember_theme::theme::*;

const MOCHA_MIN: &str = r##"[meta]
id = "t"
name = "T"
appearance = "dark"

[palette]
base = "#1e1e2e"
mantle = "#181825"
crust = "#11111b"
surface0 = "#313244"
surface1 = "#45475a"
surface2 = "#585b70"
overlay0 = "#6c7086"
overlay1 = "#7f849c"
overlay2 = "#9399b2"
text = "#cdd6f4"
subtext0 = "#a6adc8"
subtext1 = "#bac2de"
accent = "#cba6f7"
accent2 = "#f5c2e7"
success = "#a6e3a1"
warning = "#f9e2af"
danger = "#f38ba8"
"##;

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
