use ember_theme::contrast::*;
use ember_theme::palette::{Palette, Role};
use ember_theme::color::Rgb;

pub fn mocha() -> Palette {
    let mut p = Palette::filled(Rgb::new(0, 0, 0));
    for (r, h) in [(Role::Base,"#1e1e2e"),(Role::Mantle,"#181825"),(Role::Crust,"#11111b"),(Role::Surface0,"#313244"),(Role::Surface1,"#45475a"),(Role::Surface2,"#585b70"),(Role::Overlay0,"#6c7086"),(Role::Overlay1,"#7f849c"),(Role::Overlay2,"#9399b2"),(Role::Text,"#cdd6f4"),(Role::Subtext0,"#a6adc8"),(Role::Subtext1,"#bac2de"),(Role::Accent,"#cba6f7"),(Role::Accent2,"#f5c2e7"),(Role::Success,"#a6e3a1"),(Role::Warning,"#f9e2af"),(Role::Danger,"#f38ba8")] {
        p.set(r, h.parse().unwrap());
    }
    p
}
#[test] fn mocha_passes_all_rules() { assert!(check_contrast(&mocha()).is_empty()); }
#[test] fn low_text_reported() {
    let mut p = mocha(); p.set(Role::Text, "#45475a".parse().unwrap());
    let i = check_contrast(&p);
    assert!(i.iter().any(|x| x.fg == Role::Text && x.bg == Role::Base && x.ratio < 4.5));
}
#[test] fn on_accent_mocha_is_crust() { assert_eq!(on_accent(&mocha()).to_hex(), "#11111b"); }
