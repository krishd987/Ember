//! The 17 palette roles every theme defines.

use crate::color::Rgb;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::str::FromStr;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Base,
    Mantle,
    Crust,
    Surface0,
    Surface1,
    Surface2,
    Overlay0,
    Overlay1,
    Overlay2,
    Text,
    Subtext0,
    Subtext1,
    Accent,
    Accent2,
    Success,
    Warning,
    Danger,
}

impl Role {
    pub const ALL: [Role; 17] = [
        Role::Base,
        Role::Mantle,
        Role::Crust,
        Role::Surface0,
        Role::Surface1,
        Role::Surface2,
        Role::Overlay0,
        Role::Overlay1,
        Role::Overlay2,
        Role::Text,
        Role::Subtext0,
        Role::Subtext1,
        Role::Accent,
        Role::Accent2,
        Role::Success,
        Role::Warning,
        Role::Danger,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Role::Base => "base",
            Role::Mantle => "mantle",
            Role::Crust => "crust",
            Role::Surface0 => "surface0",
            Role::Surface1 => "surface1",
            Role::Surface2 => "surface2",
            Role::Overlay0 => "overlay0",
            Role::Overlay1 => "overlay1",
            Role::Overlay2 => "overlay2",
            Role::Text => "text",
            Role::Subtext0 => "subtext0",
            Role::Subtext1 => "subtext1",
            Role::Accent => "accent",
            Role::Accent2 => "accent2",
            Role::Success => "success",
            Role::Warning => "warning",
            Role::Danger => "danger",
        }
    }

    fn index(self) -> usize {
        Role::ALL.iter().position(|r| *r == self).expect("role in ALL")
    }
}

impl FromStr for Role {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Role::ALL.iter().copied().find(|r| r.key() == s).ok_or_else(|| s.to_string())
    }
}

impl Serialize for Role {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for Role {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(|k| serde::de::Error::custom(format!("unknown role \"{k}\"")))
    }
}

/// Errors from building a palette out of raw key/value pairs.
#[derive(Debug, Clone, PartialEq)]
pub enum PaletteError {
    Unknown(String),
    Missing(String),
    BadColor { key: String, value: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    colors: [Rgb; 17],
}

impl Palette {
    pub fn get(&self, role: Role) -> Rgb {
        self.colors[role.index()]
    }
    pub fn set(&mut self, role: Role, c: Rgb) {
        self.colors[role.index()] = c;
    }
    /// All roles in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = (Role, Rgb)> + '_ {
        Role::ALL.iter().map(move |r| (*r, self.get(*r)))
    }

    /// A palette filled with one colour (used as a starting point by generators).
    pub fn filled(c: Rgb) -> Self {
        Palette { colors: [c; 17] }
    }

    /// Build from raw string pairs, reporting unknown, missing and bad keys by name.
    pub fn from_pairs(map: &BTreeMap<String, String>) -> Result<Self, PaletteError> {
        if let Some(k) = map.keys().find(|k| k.parse::<Role>().is_err()) {
            return Err(PaletteError::Unknown(k.clone()));
        }
        if let Some(r) = Role::ALL.iter().find(|r| !map.contains_key(r.key())) {
            return Err(PaletteError::Missing(r.key().to_string()));
        }
        let mut p = Palette::filled(Rgb::new(0, 0, 0));
        for r in Role::ALL {
            let v = &map[r.key()];
            let c = v
                .parse::<Rgb>()
                .map_err(|_| PaletteError::BadColor { key: r.key().to_string(), value: v.clone() })?;
            p.set(r, c);
        }
        Ok(p)
    }
}

impl Serialize for Palette {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut m = s.serialize_map(Some(17))?;
        for (r, c) in self.iter() {
            m.serialize_entry(r.key(), &c.to_hex())?;
        }
        m.end()
    }
}

impl<'de> Deserialize<'de> for Palette {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let map = BTreeMap::<String, String>::deserialize(d)?;
        Palette::from_pairs(&map).map_err(|e| {
            serde::de::Error::custom(match e {
                PaletteError::Unknown(k) => format!("unknown palette role \"{k}\""),
                PaletteError::Missing(k) => format!("missing palette role \"{k}\""),
                PaletteError::BadColor { key, value } => {
                    format!("invalid color \"{value}\" for palette.{key}")
                }
            })
        })
    }
}
