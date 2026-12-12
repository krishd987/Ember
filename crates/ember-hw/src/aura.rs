//! Aura lighting: effect model and the HID messages the keyboard controller accepts.
//!
//! Message layouts are documented protocol facts (report id 0x5D; 0xB3 set
//! effect, 0xB5 set, 0xB4 apply, 0xBD per-zone power, 0xBA brightness on 0x5A).

use serde::{Deserialize, Serialize};

pub const ASUS_VID: u16 = 0x0b05;
pub const AURA_REPORT: u8 = 0x5d;
pub const INPUT_REPORT: u8 = 0x5a;
/// Product ids of laptop keyboard/lightbar controllers that speak this protocol.
pub const LAPTOP_AURA_PIDS: &[u16] = &[
    0x1a30, 0x1854, 0x1869, 0x1866, 0x19b6, 0x1822, 0x1837, 0x184a, 0x183d, 0x8502, 0x1807, 0x17e0,
    0x1abe, 0x1b4c, 0x1b6e, 0x1b2c, 0x8854, 0x1ce7, 0x1ce6, 0x1bf2, 0x1bf3, 0x1cd7, 0x1cd8, 0x4b42,
];
/// Rear/lid light controllers.
pub const REAR_LIGHT_PIDS: &[u16] = &[0x18c6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Static,
    Breathe,
    ColorCycle,
    Rainbow,
    Star,
    Rain,
    Highlight,
    Laser,
    Ripple,
    Strobe,
    Comet,
    Flash,
}

impl Effect {
    pub const ALL: [Effect; 12] = [
        Effect::Static,
        Effect::Breathe,
        Effect::ColorCycle,
        Effect::Rainbow,
        Effect::Star,
        Effect::Rain,
        Effect::Highlight,
        Effect::Laser,
        Effect::Ripple,
        Effect::Strobe,
        Effect::Comet,
        Effect::Flash,
    ];

    pub fn code(self) -> u8 {
        match self {
            Effect::Static => 0,
            Effect::Breathe => 1,
            Effect::ColorCycle => 2,
            Effect::Rainbow => 3,
            Effect::Star => 4,
            Effect::Rain => 5,
            Effect::Highlight => 6,
            Effect::Laser => 7,
            Effect::Ripple => 8,
            Effect::Strobe => 10,
            Effect::Comet => 11,
            Effect::Flash => 12,
        }
    }

    /// Effects that react to key presses (only meaningful on keyboards).
    pub fn is_reactive(self) -> bool {
        matches!(self, Effect::Highlight | Effect::Laser | Effect::Ripple)
    }

    /// Effects that use a second colour.
    pub fn uses_second_color(self) -> bool {
        matches!(self, Effect::Breathe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Slow,
    Normal,
    Fast,
}

impl Speed {
    pub fn code(self) -> u8 {
        match self {
            Speed::Slow => 0xe1,
            Speed::Normal => 0xeb,
            Speed::Fast => 0xf5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0 };
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuraState {
    pub effect: Effect,
    pub color: Color,
    pub color2: Color,
    pub speed: Speed,
    /// 0 = off … 3 = brightest.
    pub brightness: u8,
}

impl Default for AuraState {
    fn default() -> Self {
        AuraState {
            effect: Effect::Static,
            color: Color { r: 0xcb, g: 0xa6, b: 0xf7 },
            color2: Color { r: 0xf5, g: 0xc2, b: 0xe7 },
            speed: Speed::Normal,
            brightness: 2,
        }
    }
}

/// When each lighting zone is lit. These map 1:1 to the controller's power bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZonePower {
    pub boot: bool,
    pub awake: bool,
    pub sleep: bool,
    pub shutdown: bool,
}

impl ZonePower {
    pub const ON: ZonePower = ZonePower { boot: true, awake: true, sleep: false, shutdown: false };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerZones {
    pub keyboard: ZonePower,
    pub logo: ZonePower,
    pub lightbar: ZonePower,
    pub lid: ZonePower,
    pub rear: ZonePower,
}

impl Default for PowerZones {
    fn default() -> Self {
        PowerZones {
            keyboard: ZonePower::ON,
            logo: ZonePower::ON,
            lightbar: ZonePower::ON,
            lid: ZonePower::ON,
            rear: ZonePower::ON,
        }
    }
}

fn bit(on: bool, n: u8) -> u8 {
    if on { 1 << n } else { 0 }
}

/// Effect message (17 bytes).
pub fn effect_message(s: &AuraState) -> [u8; 17] {
    let mut m = [0u8; 17];
    m[0] = AURA_REPORT;
    m[1] = 0xb3;
    m[2] = 0x00; // all zones
    m[3] = s.effect.code();
    m[4] = s.color.r;
    m[5] = s.color.g;
    m[6] = s.color.b;
    m[7] = s.speed.code();
    m[8] = 0x00; // direction
    m[9] = if s.color == Color::BLACK {
        0xff // random colour
    } else if s.effect == Effect::Breathe {
        0x01 // two-colour breathing
    } else {
        0x00
    };
    m[10] = s.color2.r;
    m[11] = s.color2.g;
    m[12] = s.color2.b;
    m
}

pub const MESSAGE_SET: [u8; 5] = [AURA_REPORT, 0xb5, 0, 0, 0];
pub const MESSAGE_APPLY: [u8; 2] = [AURA_REPORT, 0xb4];

/// Per-zone power message (8 bytes).
pub fn power_message(z: &PowerZones) -> [u8; 8] {
    let k = &z.keyboard;
    let l = &z.logo;
    let keyb = bit(l.boot, 0)
        | bit(k.boot, 1)
        | bit(l.awake, 2)
        | bit(k.awake, 3)
        | bit(l.sleep, 4)
        | bit(k.sleep, 5)
        | bit(l.shutdown, 6)
        | bit(k.shutdown, 7);
    let b = &z.lightbar;
    let bar = bit(b.awake, 0) | bit(b.boot, 1) | bit(b.awake, 2) | bit(b.sleep, 3) | bit(b.shutdown, 4);
    let d = &z.lid;
    let lid = bit(d.boot, 0)
        | bit(d.awake, 1)
        | bit(d.sleep, 2)
        | bit(d.shutdown, 3)
        | bit(d.boot, 4)
        | bit(d.awake, 5)
        | bit(d.sleep, 6)
        | bit(d.shutdown, 7);
    let r = &z.rear;
    let rear = bit(r.boot, 0)
        | bit(r.awake, 1)
        | bit(r.sleep, 2)
        | bit(r.shutdown, 3)
        | bit(r.boot, 4)
        | bit(r.awake, 5)
        | bit(r.sleep, 6)
        | bit(r.shutdown, 7);
    [AURA_REPORT, 0xbd, 0x01, keyb, bar, lid, rear, 0xff]
}

/// Keyboard backlight brightness (0..=3), sent as a feature report on the 0x5A interface.
pub fn brightness_message(level: u8) -> [u8; 5] {
    [INPUT_REPORT, 0xba, 0xc5, 0xc4, level.min(3)]
}

/// Feature reports that show one per-key colour frame: a "start custom
/// lighting" report, eleven packets of key LEDs (16 each, 7 in the last), and
/// one packet for the logo, lightbar and lid LEDs. Every report is 64 bytes.
pub fn per_key_packets(frame: &[Color; crate::keyboard::LED_COUNT]) -> Vec<[u8; 64]> {
    use crate::keyboard::{KEY_LEDS, LED_COUNT};
    let mut out = Vec::with_capacity(13);
    let mut init = [0u8; 64];
    init[..3].copy_from_slice(&[AURA_REPORT, 0xbc, 0x00]);
    out.push(init);

    let header = |kind: u8, start: u8, count: u8| {
        let mut p = [0u8; 64];
        p[..9].copy_from_slice(&[AURA_REPORT, 0xbc, 0x00, 0x01, kind, if kind == 0x01 { 0x01 } else { 0 }, start, count, 0]);
        p
    };
    let fill = |p: &mut [u8; 64], leds: &[Color]| {
        for (i, c) in leds.iter().enumerate() {
            p[9 + 3 * i..12 + 3 * i].copy_from_slice(&[c.r, c.g, c.b]);
        }
    };
    for start in (0..KEY_LEDS).step_by(16) {
        let count = (KEY_LEDS - start).min(16);
        let mut p = header(0x01, start as u8, count as u8);
        fill(&mut p, &frame[start..start + count]);
        out.push(p);
    }
    let mut extras = header(0x04, 0, 0);
    fill(&mut extras, &frame[KEY_LEDS..LED_COUNT]);
    out.push(extras);
    out
}
