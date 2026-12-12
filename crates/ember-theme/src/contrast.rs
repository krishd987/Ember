//! Fixed readability rules every theme must pass.

use crate::color::{contrast_ratio, Rgb};
use crate::palette::{Palette, Role};

#[derive(Debug, Clone, PartialEq)]
pub struct ContrastIssue {
    pub fg: Role,
    pub bg: Role,
    pub ratio: f64,
    pub min: f64,
}

pub const RULES: &[(Role, Role, f64)] = &[
    (Role::Text, Role::Base, 4.5),
    (Role::Text, Role::Surface0, 4.5),
    (Role::Subtext0, Role::Base, 4.5),
    (Role::Subtext1, Role::Surface0, 4.5),
    (Role::Accent, Role::Base, 3.0),
    (Role::Success, Role::Base, 3.0),
    (Role::Warning, Role::Base, 3.0),
    (Role::Danger, Role::Base, 3.0),
];

pub const ON_ACCENT_MIN: f64 = 4.5;

/// Which role labels accent-filled buttons: Crust or Text, whichever reads better.
pub fn on_accent_role(p: &Palette) -> Role {
    let a = p.get(Role::Accent);
    if contrast_ratio(p.get(Role::Crust), a) >= contrast_ratio(p.get(Role::Text), a) {
        Role::Crust
    } else {
        Role::Text
    }
}

pub fn on_accent(p: &Palette) -> Rgb {
    p.get(on_accent_role(p))
}

pub fn check_contrast(p: &Palette) -> Vec<ContrastIssue> {
    let mut out: Vec<ContrastIssue> = RULES
        .iter()
        .filter_map(|&(fg, bg, min)| {
            let ratio = contrast_ratio(p.get(fg), p.get(bg));
            (ratio < min).then_some(ContrastIssue { fg, bg, ratio, min })
        })
        .collect();
    let fg = on_accent_role(p);
    let ratio = contrast_ratio(p.get(fg), p.get(Role::Accent));
    if ratio < ON_ACCENT_MIN {
        out.push(ContrastIssue { fg, bg: Role::Accent, ratio, min: ON_ACCENT_MIN });
    }
    out
}
