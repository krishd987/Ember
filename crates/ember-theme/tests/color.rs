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
