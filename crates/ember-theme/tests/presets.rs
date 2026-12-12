use ember_theme::contrast::check_contrast;
use ember_theme::palette::Role;
use ember_theme::presets::*;
use ember_theme::theme::Appearance;
use ember_theme::wallpaper::resolve_wallpapers;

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
#[test] fn mocha_exact() {
    let p = preset("catppuccin-mocha").unwrap().palette;
    let want = ["#1e1e2e","#181825","#11111b","#313244","#45475a","#585b70","#6c7086","#7f849c","#9399b2","#cdd6f4","#a6adc8","#bac2de","#cba6f7","#f5c2e7","#a6e3a1","#f9e2af","#f38ba8"];
    for (r, h) in Role::ALL.iter().zip(want) { assert_eq!(p.get(*r).to_hex(), h, "{r:?}"); }
}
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
