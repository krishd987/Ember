//! Which laptops Ember will write to. Everything else is read-only.
//!
//! A model joins this list only after someone has run the bring-up checklist
//! (docs/HARDWARE_TESTING.md) on real hardware.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ModelSupport {
    /// Model code prefix as reported by the BIOS (e.g. "G732LXS").
    pub prefix: &'static str,
    pub name: &'static str,
    pub perf_modes: bool,
    pub fan_curves: bool,
    pub aura: bool,
    /// Keyboard lighting layout, if known.
    pub keyboard: KeyboardLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLayout {
    PerKey,
    FourZone,
    SingleZone,
    Unknown,
}

pub const VERIFIED: &[ModelSupport] = &[ModelSupport {
    prefix: "G732LXS",
    name: "Strix SCAR 17 (2020)",
    perf_modes: true,
    fan_curves: true,
    aura: true,
    // The 2020 SCAR 17 ships a per-key RGB keyboard plus lightbar and logo.
    keyboard: KeyboardLayout::PerKey,
}];

/// Extract the model code from a BIOS product string such as
/// "ROG Strix G732LXS_G732LXS" → "G732LXS".
pub fn model_code(product: &str) -> String {
    let last = product.split_whitespace().last().unwrap_or("");
    last.split('_').next().unwrap_or("").to_ascii_uppercase()
}

pub fn lookup(product: &str) -> Option<&'static ModelSupport> {
    let code = model_code(product);
    if code.is_empty() {
        return None;
    }
    VERIFIED.iter().find(|m| code.starts_with(m.prefix))
}
