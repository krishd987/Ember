//! Per-key keyboard layouts: where each key sits and which LEDs light it.
//!
//! LED numbers are positions in the 178-LED per-key frame (see
//! `aura::per_key_packets`). They were worked out from public protocol
//! references (asusctl's packet table and g-helper's key map), not copied code.
//! Wide keys (Backspace, Enter, Shift, Space) are lit by several LEDs.

use serde::Serialize;

/// LEDs in one per-key frame: 167 key LEDs plus logo, lightbar and lid lights.
pub const LED_COUNT: usize = 178;
/// LEDs 0..KEY_LEDS are keys; the rest go in the final "extras" packet.
pub const KEY_LEDS: usize = 167;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    Key,
    Logo,
    Lightbar,
    Lid,
}

#[derive(Debug, Clone, Serialize)]
pub struct Key {
    /// Stable id used in settings, e.g. "esc", "f1", "space".
    pub id: &'static str,
    /// Text printed on the key.
    pub label: &'static str,
    pub group: Group,
    /// Position and size in key units (1.0 = the width of "A").
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub leds: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KeyboardLayout {
    pub name: &'static str,
    pub width: f32,
    pub height: f32,
    pub keys: Vec<Key>,
}

/// One entry in a row: (id, label, width, leds). An empty id is a gap.
type Cell = (&'static str, &'static str, f32, &'static [u8]);

const GAP: &str = "";

/// 2020 Strix per-key keyboard without numpad (SCAR 15 G532 / SCAR 17 G732).
const STRIX_2020: &[(f32, &[Cell])] = &[
    (0.7, &[
        (GAP, "", 2.6, &[]),
        ("vol_down", "Vol−", 1.0, &[2]),
        ("vol_up", "Vol+", 1.0, &[3]),
        ("mic_mute", "Mic", 1.0, &[4]),
        ("app_key", "App", 1.0, &[5, 6]),
    ]),
    (1.0, &[
        ("esc", "Esc", 1.0, &[21]),
        (GAP, "", 0.6, &[]),
        ("f1", "F1", 1.0, &[23]), ("f2", "F2", 1.0, &[24]), ("f3", "F3", 1.0, &[25]), ("f4", "F4", 1.0, &[26]),
        (GAP, "", 0.7, &[]),
        ("f5", "F5", 1.0, &[28]), ("f6", "F6", 1.0, &[29]), ("f7", "F7", 1.0, &[30]), ("f8", "F8", 1.0, &[31]),
        (GAP, "", 0.7, &[]),
        ("f9", "F9", 1.0, &[33]), ("f10", "F10", 1.0, &[34]), ("f11", "F11", 1.0, &[35]), ("f12", "F12", 1.0, &[36]),
        (GAP, "", 0.4, &[]),
        ("del", "Del", 1.0, &[37, 38]),
    ]),
    (1.0, &[
        ("grave", "`", 1.0, &[42]),
        ("1", "1", 1.0, &[43]), ("2", "2", 1.0, &[44]), ("3", "3", 1.0, &[45]), ("4", "4", 1.0, &[46]),
        ("5", "5", 1.0, &[47]), ("6", "6", 1.0, &[48]), ("7", "7", 1.0, &[49]), ("8", "8", 1.0, &[50]),
        ("9", "9", 1.0, &[51]), ("0", "0", 1.0, &[52]), ("minus", "-", 1.0, &[53]), ("equals", "=", 1.0, &[54]),
        ("backspace", "Backspace", 2.0, &[55, 56, 57]),
        (GAP, "", 0.4, &[]),
        ("home", "Home", 1.0, &[58]),
    ]),
    (1.0, &[
        ("tab", "Tab", 1.5, &[63]),
        ("q", "Q", 1.0, &[64]), ("w", "W", 1.0, &[65]), ("e", "E", 1.0, &[66]), ("r", "R", 1.0, &[67]),
        ("t", "T", 1.0, &[68]), ("y", "Y", 1.0, &[69]), ("u", "U", 1.0, &[70]), ("i", "I", 1.0, &[71]),
        ("o", "O", 1.0, &[72]), ("p", "P", 1.0, &[73]), ("lbracket", "[", 1.0, &[74]), ("rbracket", "]", 1.0, &[75]),
        ("backslash", "\\", 1.5, &[76]),
        (GAP, "", 0.4, &[]),
        ("pgup", "PgUp", 1.0, &[79]),
    ]),
    (1.0, &[
        ("caps", "Caps", 1.75, &[84]),
        ("a", "A", 1.0, &[85]), ("s", "S", 1.0, &[86]), ("d", "D", 1.0, &[87]), ("f", "F", 1.0, &[88]),
        ("g", "G", 1.0, &[89]), ("h", "H", 1.0, &[90]), ("j", "J", 1.0, &[91]), ("k", "K", 1.0, &[92]),
        ("l", "L", 1.0, &[93]), ("semicolon", ";", 1.0, &[94]), ("quote", "'", 1.0, &[95]),
        ("enter", "Enter", 2.25, &[96, 97, 98, 99]),
        (GAP, "", 0.4, &[]),
        ("pgdn", "PgDn", 1.0, &[100]),
    ]),
    (1.0, &[
        ("lshift", "Shift", 2.25, &[105, 106]),
        ("z", "Z", 1.0, &[107]), ("x", "X", 1.0, &[108]), ("c", "C", 1.0, &[109]), ("v", "V", 1.0, &[110]),
        ("b", "B", 1.0, &[111]), ("n", "N", 1.0, &[112]), ("m", "M", 1.0, &[113]), ("comma", ",", 1.0, &[114]),
        ("period", ".", 1.0, &[115]), ("slash", "/", 1.0, &[116]),
        ("rshift", "Shift", 2.75, &[117, 118, 119, 120]),
        (GAP, "", 0.4, &[]),
        ("end", "End", 1.0, &[121]),
    ]),
    (1.0, &[
        ("lctrl", "Ctrl", 1.0, &[126]),
        ("lfn", "Fn", 1.0, &[127]),
        ("win", "Win", 1.0, &[128]),
        ("lalt", "Alt", 1.0, &[129]),
        ("space", "", 5.8, &[130, 131, 132, 133, 134]),
        ("ralt", "Alt", 1.0, &[135]),
        ("prtsc", "PrtSc", 1.0, &[136]),
        ("rctrl", "Ctrl", 1.0, &[137]),
        (GAP, "", 1.6, &[]),
        ("up", "↑", 1.0, &[139]),
        ("rfn", "Fn", 1.0, &[142]),
    ]),
    (1.0, &[
        (GAP, "", 13.4, &[]),
        ("left", "←", 1.0, &[159]),
        ("down", "↓", 1.0, &[160]),
        ("right", "→", 1.0, &[161]),
    ]),
];

fn build(name: &'static str, rows: &[(f32, &[Cell])]) -> KeyboardLayout {
    let mut keys = Vec::new();
    let mut y = 0.0;
    let mut width: f32 = 0.0;
    for (h, cells) in rows {
        let mut x = 0.0;
        for (id, label, w, leds) in cells.iter() {
            if !id.is_empty() {
                keys.push(Key { id, label, group: Group::Key, x, y, w: *w, h: *h, leds: leds.to_vec() });
            }
            x += w;
        }
        width = width.max(x);
        y += h;
    }
    // Lights around the keyboard: logo on the lid, lightbar along the front
    // edge (left to right), and the two lid strips.
    let below = y + 0.4;
    keys.push(Key { id: "logo", label: "Logo", group: Group::Logo, x: width / 2.0 - 0.75, y: -2.2, w: 1.5, h: 1.2, leds: vec![167] });
    keys.push(Key { id: "lid_left", label: "Lid left", group: Group::Lid, x: 0.0, y: -2.2, w: 4.0, h: 0.4, leds: vec![176] });
    keys.push(Key { id: "lid_right", label: "Lid right", group: Group::Lid, x: width - 4.0, y: -2.2, w: 4.0, h: 0.4, leds: vec![177] });
    const BAR: [(&str, &str, u8); 6] = [
        ("bar_1", "Lightbar 1", 174),
        ("bar_2", "Lightbar 2", 173),
        ("bar_3", "Lightbar 3", 172),
        ("bar_4", "Lightbar 4", 171),
        ("bar_5", "Lightbar 5", 170),
        ("bar_6", "Lightbar 6", 169),
    ];
    let seg = width / BAR.len() as f32;
    for (i, (id, label, led)) in BAR.iter().enumerate() {
        keys.push(Key { id, label, group: Group::Lightbar, x: i as f32 * seg, y: below, w: seg, h: 0.35, leds: vec![*led] });
    }
    KeyboardLayout { name, width, height: below + 0.35, keys }
}

/// Model code prefixes (from the BIOS product name) that use the 2020 layout.
const STRIX_2020_MODELS: &[&str] = &["G732LXS", "G732LWS", "G732LW", "G732LV", "G532LWS", "G532LW", "G532LV"];

/// The per-key layout for a laptop, if Ember knows it.
pub fn layout_for(product: &str) -> Option<KeyboardLayout> {
    let code = crate::models::model_code(product);
    STRIX_2020_MODELS
        .iter()
        .any(|m| code.starts_with(m))
        .then(|| build("Strix 2020 per-key (no numpad)", STRIX_2020))
}

/// Build a full LED frame: keys in `chosen` (by id) get their colour, every
/// other light gets `base`, and LED slots no key uses stay off.
pub fn frame(
    layout: &KeyboardLayout,
    base: crate::aura::Color,
    chosen: &std::collections::BTreeMap<String, crate::aura::Color>,
) -> [crate::aura::Color; LED_COUNT] {
    let mut f = [crate::aura::Color::BLACK; LED_COUNT];
    for k in &layout.keys {
        let c = chosen.get(k.id).copied().unwrap_or(base);
        for led in &k.leds {
            f[*led as usize] = c;
        }
    }
    f
}
