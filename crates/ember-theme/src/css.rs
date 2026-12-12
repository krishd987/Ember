//! Export a theme as CSS custom properties. The UI reads only these.

use crate::contrast::on_accent;
use crate::theme::{CardStyle, Density, Easing, Theme};
use std::fmt::Write;

/// Compact number: up to 3 decimals, no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn flag(b: bool) -> &'static str {
    if b { "1" } else { "0" }
}

/// Declarations only (`--name: value;` per line), for inline styles.
pub fn css_declarations(t: &Theme) -> String {
    let mut o = String::new();
    let mut line = |k: &str, v: String| {
        let _ = writeln!(o, "  --ember-{k}: {v};");
    };
    for (r, c) in t.palette.iter() {
        line(r.key(), c.to_hex());
        line(&format!("{}-rgb", r.key()), format!("{} {} {}", c.r, c.g, c.b));
    }
    line("on-accent", on_accent(&t.palette).to_hex());

    let ty = &t.typography;
    line("font-ui", format!("'{}', system-ui, sans-serif", ty.ui_font));
    line("font-mono", format!("'{}', ui-monospace, monospace", ty.mono_font));
    line("scale", num(ty.scale_percent as f64 / 100.0));
    line(
        "density",
        match ty.density {
            Density::Compact => "compact",
            Density::Cozy => "cozy",
            Density::Comfortable => "comfortable",
        }
        .into(),
    );
    line("heading-weight", ty.heading_weight.to_string());
    line("body-weight", ty.body_weight.to_string());
    line("num-tracking", format!("{}em", num(ty.numeric_letter_spacing_em)));

    let s = &t.shape;
    line("radius", format!("{}px", s.radius_px));
    line("radius-card", format!("{}px", s.radius_card_px.unwrap_or(s.radius_px)));
    line("radius-button", format!("{}px", s.radius_button_px.unwrap_or(s.radius_px)));
    line("radius-input", format!("{}px", s.radius_input_px.unwrap_or(s.radius_px)));
    line("border-width", format!("{}px", s.border_width_px));
    line("border-color", format!("var(--ember-{})", s.border_role.key()));
    line("card-opacity", num(s.card_opacity));
    line("blur", format!("{}px", s.blur_px));
    line("shadow-depth", s.shadow_depth.to_string());
    line(
        "card-style",
        match s.card_style {
            CardStyle::Flat => "flat",
            CardStyle::Gradient => "gradient",
        }
        .into(),
    );

    let m = &t.motion;
    let dur = if m.speed <= 0.0 { 0 } else { (220.0 / m.speed).round() as u32 };
    line("dur", format!("{dur}ms"));
    line(
        "ease",
        match m.easing {
            Easing::Spring => "cubic-bezier(0.34, 1.56, 0.64, 1)",
            Easing::EaseOut => "cubic-bezier(0.22, 1, 0.36, 1)",
            Easing::Linear => "linear",
        }
        .into(),
    );
    line("page-transitions", flag(m.page_transitions).into());
    line("number-tween", flag(m.number_tween).into());
    line("hover-micro", flag(m.hover_micro).into());

    let l = &t.layout;
    line("rail-width", format!("{}px", l.rail_width_px));
    line("rail-collapsed", flag(l.rail_collapsed).into());
    line("overview-columns", l.overview_columns.to_string());
    line("show-graphs", flag(l.show_graphs).into());
    line("compact", flag(l.compact).into());

    let w = &t.wallpaper;
    line("overlay-dim", num(w.overlay_dim));
    line("backdrop-blur", format!("{}px", w.backdrop_blur_px));
    line("parallax", num(if m.speed <= 0.0 { 0.0 } else { w.parallax }));
    o
}

/// A complete `:root { … }` block.
pub fn to_css_vars(t: &Theme) -> String {
    format!(":root {{\n{}}}\n", css_declarations(t))
}
