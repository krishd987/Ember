use ember_theme::auto::*;
use ember_theme::color::{to_oklch, Rgb};
use ember_theme::contrast::check_contrast;
use ember_theme::palette::Role;
use ember_theme::theme::Appearance;

fn rgb(s: &str) -> Rgb { s.parse().unwrap() }
fn mix(a: &str, na: usize, b: &str, nb: usize) -> Vec<Rgb> {
    let mut v = vec![rgb(a); na]; v.extend(vec![rgb(b); nb]); v
}
fn hue_diff(a: f64, b: f64) -> f64 { let d = (a - b).abs() % 360.0; d.min(360.0 - d) }

#[test] fn monochrome_still_passes() {
    let (p, _) = extract_palette(&vec![rgb("#808080"); 64], None);
    assert!(check_contrast(&p).is_empty(), "{:?}", check_contrast(&p));
}
#[test] fn tiny_two_color_image_no_panic() {
    let px = ["#000000", "#ffffff", "#000000", "#ffffff"].map(rgb);
    let (p, _) = extract_palette(&px, None);
    assert!(check_contrast(&p).is_empty());
}
#[test] fn dark_navy_pink_picks_pink_accent() {
    let (p, a) = extract_palette(&mix("#1a1b3a", 70, "#f5a3c7", 30), None);
    assert_eq!(a, Appearance::Dark);
    assert!(hue_diff(to_oklch(p.get(Role::Accent)).2, to_oklch(rgb("#f5a3c7")).2) <= 30.0);
    assert!(check_contrast(&p).is_empty());
}
#[test] fn light_image_is_light() {
    let (p, a) = extract_palette(&mix("#f4efe6", 90, "#6b8f71", 10), None);
    assert_eq!(a, Appearance::Light);
    assert!(check_contrast(&p).is_empty());
}
#[test] fn deterministic() {
    let px = mix("#1a1b3a", 70, "#f5a3c7", 30);
    assert_eq!(extract_palette(&px, None), extract_palette(&px, None));
}
#[test] fn hint_overrides_detection() {
    let (p, a) = extract_palette(&mix("#f4efe6", 90, "#6b8f71", 10), Some(Appearance::Dark));
    assert_eq!(a, Appearance::Dark);
    assert!(check_contrast(&p).is_empty());
}
#[test] fn from_file_png() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("wall paper.png");
    let img = image::RgbImage::from_fn(300, 200, |x, y| if (x + y) % 3 == 0 { image::Rgb([245, 163, 199]) } else { image::Rgb([26, 27, 58]) });
    img.save(&path).unwrap();
    let t = auto_theme_from_image(&path).unwrap();
    assert_eq!(t.meta.id, "auto");
    assert_eq!(t.wallpaper.default.as_deref(), Some("auto"));
    assert!(check_contrast(&t.palette).is_empty());
}
#[test] fn undecodable_file_errors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.png");
    std::fs::write(&path, b"not an image").unwrap();
    assert!(matches!(auto_theme_from_image(&path), Err(AutoError::Decode(_))));
}
