//! Colour primitives: hex parsing, WCAG contrast, OKLab conversion.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ColorError {
    #[error("invalid hex color \"{0}\" (expected #rgb or #rrggbb)")]
    InvalidHex(String),
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }
    pub fn to_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl FromStr for Rgb {
    type Err = ColorError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ColorError::InvalidHex(s.to_string());
        let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(err());
        }
        let digit = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).map_err(|_| err());
        let pair = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).map_err(|_| err());
        match h.len() {
            3 => Ok(Rgb::new(digit(0)? * 17, digit(1)? * 17, digit(2)? * 17)),
            6 => Ok(Rgb::new(pair(0)?, pair(2)?, pair(4)?)),
            _ => Err(err()),
        }
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

fn srgb_to_linear(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// WCAG 2.x relative luminance.
pub fn relative_luminance(c: Rgb) -> f64 {
    0.2126 * srgb_to_linear(c.r) + 0.7152 * srgb_to_linear(c.g) + 0.0722 * srgb_to_linear(c.b)
}

/// WCAG contrast ratio, order-independent (1.0 ..= 21.0).
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Oklab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}

pub fn to_oklab(c: Rgb) -> Oklab {
    let (r, g, b) = (srgb_to_linear(c.r), srgb_to_linear(c.g), srgb_to_linear(c.b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    Oklab {
        l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    }
}

pub fn from_oklab(o: Oklab) -> Rgb {
    let l = (o.l + 0.3963377774 * o.a + 0.2158037573 * o.b).powi(3);
    let m = (o.l - 0.1055613458 * o.a - 0.0638541728 * o.b).powi(3);
    let s = (o.l - 0.0894841775 * o.a - 1.2914855480 * o.b).powi(3);
    Rgb::new(
        linear_to_srgb(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        linear_to_srgb(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        linear_to_srgb(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s),
    )
}

/// OKLCh helpers (hue in degrees, 0..360).
pub fn to_oklch(c: Rgb) -> (f64, f64, f64) {
    let o = to_oklab(c);
    let ch = (o.a * o.a + o.b * o.b).sqrt();
    let h = o.b.atan2(o.a).to_degrees().rem_euclid(360.0);
    (o.l, ch, h)
}

pub fn from_oklch(l: f64, c: f64, h_deg: f64) -> Rgb {
    let h = h_deg.to_radians();
    from_oklab(Oklab { l: l.clamp(0.0, 1.0), a: c * h.cos(), b: c * h.sin() })
}

/// Move `fg`'s OKLab lightness away from `bg` in 0.01 steps (keeping a/b)
/// until the contrast reaches `min` or L hits 0 or 1.
pub fn nudge_to_contrast(fg: Rgb, bg: Rgb, min: f64) -> Rgb {
    if contrast_ratio(fg, bg) >= min {
        return fg;
    }
    let mut o = to_oklab(fg);
    let bl = to_oklab(bg).l;
    // Go lighter when the background is dark, darker when it's light; if that
    // direction can't reach the target, try the other one.
    let primary = if bl < 0.6 { 1.0 } else { -1.0 };
    for dir in [primary, -primary] {
        let mut cur = o;
        loop {
            cur.l = (cur.l + 0.01 * dir).clamp(0.0, 1.0);
            let c = from_oklab(cur);
            if contrast_ratio(c, bg) >= min {
                return c;
            }
            if cur.l <= 0.0 || cur.l >= 1.0 {
                break;
            }
        }
        o = to_oklab(fg);
    }
    // Last resort: pure black/white, whichever contrasts more.
    let (w, k) = (Rgb::new(255, 255, 255), Rgb::new(0, 0, 0));
    if contrast_ratio(w, bg) > contrast_ratio(k, bg) { w } else { k }
}
