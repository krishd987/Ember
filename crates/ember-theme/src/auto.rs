//! "Auto from wallpaper": derive a readable palette from an image.
//!
//! OKLab k-means (k = 8, fixed-seed k-means++) finds the image's main colours;
//! neutrals take the dominant hue, the accent takes the most colourful
//! well-represented cluster, then every readability rule is enforced.

use crate::color::{from_oklch, nudge_to_contrast, to_oklab, Oklab, Rgb};
use crate::contrast::{check_contrast, on_accent_role, ON_ACCENT_MIN};
use crate::palette::{Palette, Role};
use crate::theme::{
    Appearance, Layout, Meta, Mood, Motion, Shape, Theme, Typography, WallpaperItem, WallpaperMood,
    WallpaperSettings,
};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AutoError {
    #[error("could not read the image: {0}")]
    Decode(String),
    #[error("the image has no pixels")]
    Empty,
}

const K: usize = 8;
const MAX_ITER: usize = 20;

struct XorShift(u32);
impl XorShift {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn unit(&mut self) -> f64 {
        self.next() as f64 / u32::MAX as f64
    }
}

#[derive(Clone, Copy, Debug)]
struct Cluster {
    lab: Oklab,
    weight: f64,
}

fn dist2(a: Oklab, b: Oklab) -> f64 {
    (a.l - b.l).powi(2) + (a.a - b.a).powi(2) + (a.b - b.b).powi(2)
}

fn chroma(o: Oklab) -> f64 {
    (o.a * o.a + o.b * o.b).sqrt()
}

fn hue(o: Oklab) -> f64 {
    o.b.atan2(o.a).to_degrees().rem_euclid(360.0)
}

fn hue_gap(a: f64, b: f64) -> f64 {
    let d = (a - b).abs() % 360.0;
    d.min(360.0 - d)
}

/// Distinct colours with their pixel counts, in first-seen order (deterministic).
fn distinct(pixels: &[Rgb]) -> Vec<(Oklab, f64)> {
    let mut idx: HashMap<Rgb, usize> = HashMap::new();
    let mut out: Vec<(Rgb, f64)> = Vec::new();
    for p in pixels {
        match idx.get(p) {
            Some(&i) => out[i].1 += 1.0,
            None => {
                idx.insert(*p, out.len());
                out.push((*p, 1.0));
            }
        }
    }
    out.into_iter().map(|(c, n)| (to_oklab(c), n)).collect()
}

fn kmeans(points: &[(Oklab, f64)]) -> Vec<Cluster> {
    if points.len() <= K {
        return points.iter().map(|&(lab, weight)| Cluster { lab, weight }).collect();
    }
    let mut rng = XorShift(0x9E37_79B9);
    // k-means++ seeding, weighted by pixel count.
    let total: f64 = points.iter().map(|p| p.1).sum();
    let mut pick = rng.unit() * total;
    let mut first = 0;
    for (i, p) in points.iter().enumerate() {
        pick -= p.1;
        if pick <= 0.0 {
            first = i;
            break;
        }
    }
    let mut centers = vec![points[first].0];
    while centers.len() < K {
        let d: Vec<f64> = points
            .iter()
            .map(|(p, w)| w * centers.iter().map(|c| dist2(*p, *c)).fold(f64::MAX, f64::min))
            .collect();
        let sum: f64 = d.iter().sum();
        if sum <= 0.0 {
            break;
        }
        let mut t = rng.unit() * sum;
        let mut chosen = points.len() - 1;
        for (i, di) in d.iter().enumerate() {
            t -= di;
            if t <= 0.0 {
                chosen = i;
                break;
            }
        }
        centers.push(points[chosen].0);
    }
    let mut weights = vec![0.0; centers.len()];
    for _ in 0..MAX_ITER {
        let mut acc = vec![(0.0, 0.0, 0.0, 0.0); centers.len()];
        for (p, w) in points {
            let (ci, _) = centers
                .iter()
                .enumerate()
                .map(|(i, c)| (i, dist2(*p, *c)))
                .fold((0, f64::MAX), |b, x| if x.1 < b.1 { x } else { b });
            let a = &mut acc[ci];
            a.0 += p.l * w;
            a.1 += p.a * w;
            a.2 += p.b * w;
            a.3 += w;
        }
        let mut moved = false;
        for (i, a) in acc.iter().enumerate() {
            if a.3 > 0.0 {
                let n = Oklab { l: a.0 / a.3, a: a.1 / a.3, b: a.2 / a.3 };
                if dist2(n, centers[i]) > 1e-12 {
                    moved = true;
                }
                centers[i] = n;
            }
            weights[i] = a.3;
        }
        if !moved {
            break;
        }
    }
    centers
        .into_iter()
        .zip(weights)
        .filter(|(_, w)| *w > 0.0)
        .map(|(lab, weight)| Cluster { lab, weight })
        .collect()
}

fn weighted_median_l(points: &[(Oklab, f64)]) -> f64 {
    let mut v: Vec<(f64, f64)> = points.iter().map(|(p, w)| (p.l, *w)).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = v.iter().map(|x| x.1).sum::<f64>() / 2.0;
    let mut acc = 0.0;
    for (l, w) in &v {
        acc += w;
        if acc >= half {
            return *l;
        }
    }
    v.last().map(|x| x.0).unwrap_or(0.0)
}

/// Pick a palette for these pixels. Never panics; an empty slice gets a neutral dark palette.
pub fn extract_palette(pixels: &[Rgb], hint: Option<Appearance>) -> (Palette, Appearance) {
    let points = distinct(pixels);
    let clusters = kmeans(&points);
    let total: f64 = clusters.iter().map(|c| c.weight).sum::<f64>().max(1e-9);

    let appearance = hint.unwrap_or(if points.is_empty() || weighted_median_l(&points) < 0.6 {
        Appearance::Dark
    } else {
        Appearance::Light
    });
    let dark = appearance == Appearance::Dark;
    let sign = if dark { 1.0 } else { -1.0 };

    // Neutrals: hue of the largest cluster, very low chroma.
    let largest = clusters.iter().max_by(|a, b| a.weight.total_cmp(&b.weight));
    let (n_hue, n_chroma) = largest.map(|c| (hue(c.lab), chroma(c.lab).min(0.04))).unwrap_or((270.0, 0.02));
    let base_l = if dark { 0.18 } else { 0.96 };
    let n = |l: f64| from_oklch(l, n_chroma, n_hue);
    let ink = |l: f64| from_oklch(l, n_chroma.min(0.02), n_hue);

    let mut p = Palette::filled(n(base_l));
    p.set(Role::Mantle, n(base_l - 0.02));
    p.set(Role::Crust, n(base_l - 0.04));
    p.set(Role::Surface0, n(base_l + sign * 0.06));
    p.set(Role::Surface1, n(base_l + sign * 0.10));
    p.set(Role::Surface2, n(base_l + sign * 0.14));
    p.set(Role::Overlay0, n(base_l + sign * 0.22));
    p.set(Role::Overlay1, n(base_l + sign * 0.27));
    p.set(Role::Overlay2, n(base_l + sign * 0.32));
    p.set(Role::Text, ink(if dark { 0.90 } else { 0.35 }));
    p.set(Role::Subtext1, ink(if dark { 0.82 } else { 0.43 }));
    p.set(Role::Subtext0, ink(if dark { 0.74 } else { 0.50 }));

    // Accent: most colourful cluster, weighted by how much of the image it covers.
    let score = |c: &Cluster| chroma(c.lab) * (c.weight / total).sqrt();
    let mut ranked: Vec<&Cluster> = clusters.iter().collect();
    ranked.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let accent_l = if dark { 0.75 } else { 0.50 };
    let (a_hue, a_chroma) = match ranked.first() {
        Some(c) if chroma(c.lab) >= 0.03 => (hue(c.lab), chroma(c.lab).min(0.15)),
        _ => (300.0, 0.10),
    };
    p.set(Role::Accent, from_oklch(accent_l, a_chroma, a_hue));
    let a2_hue = ranked
        .iter()
        .skip(1)
        .find(|c| chroma(c.lab) >= 0.03 && hue_gap(hue(c.lab), a_hue) >= 30.0)
        .map(|c| hue(c.lab))
        .unwrap_or((a_hue + 40.0).rem_euclid(360.0));
    p.set(Role::Accent2, from_oklch(accent_l, a_chroma, a2_hue));
    p.set(Role::Success, from_oklch(accent_l, 0.12, 145.0));
    p.set(Role::Warning, from_oklch(accent_l, 0.12, 85.0));
    p.set(Role::Danger, from_oklch(accent_l, 0.12, 25.0));

    enforce_contrast(&mut p);
    (p, appearance)
}

fn enforce_contrast(p: &mut Palette) {
    for _ in 0..5 {
        let issues = check_contrast(p);
        if issues.is_empty() {
            return;
        }
        for i in issues {
            if i.bg == Role::Accent {
                // Label on accent too weak: move the accent away from the label colour.
                let label = p.get(on_accent_role(p));
                p.set(Role::Accent, nudge_to_contrast(p.get(Role::Accent), label, ON_ACCENT_MIN));
            } else {
                p.set(i.fg, nudge_to_contrast(p.get(i.fg), p.get(i.bg), i.min));
            }
        }
    }
}

/// Build the "Auto (from wallpaper)" theme from an image file.
pub fn auto_theme_from_image(path: &Path) -> Result<Theme, AutoError> {
    let img = image::open(path).map_err(|e| AutoError::Decode(e.to_string()))?.to_rgb8();
    if img.width() == 0 || img.height() == 0 {
        return Err(AutoError::Empty);
    }
    let (w, h) = (img.width(), img.height());
    let scale = (128.0 / w.max(h) as f64).min(1.0);
    let (tw, th) = (((w as f64 * scale).round() as u32).max(1), ((h as f64 * scale).round() as u32).max(1));
    let small = image::imageops::thumbnail(&img, tw, th);
    let pixels: Vec<Rgb> = small.pixels().map(|p| Rgb::new(p[0], p[1], p[2])).collect();
    let (palette, appearance) = extract_palette(&pixels, None);
    // Keep a sanity check: never hand out a palette that is all one colour.
    debug_assert_ne!(palette.get(Role::Text), palette.get(Role::Base));
    Ok(Theme {
        meta: Meta {
            id: "auto".into(),
            name: "Auto (from wallpaper)".into(),
            appearance,
            mood: Mood::Muted,
            source: None,
        },
        palette,
        typography: Typography::default(),
        shape: Shape::default(),
        motion: Motion::default(),
        layout: Layout::default(),
        wallpaper: WallpaperSettings {
            default: Some("auto".into()),
            items: vec![WallpaperItem {
                id: "auto".into(),
                path: path.to_string_lossy().into_owned(),
                mood: WallpaperMood::Calm,
                overlay_dim: None,
            }],
            ..WallpaperSettings::default()
        },
    })
}
