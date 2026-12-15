//! Aura lighting over HID, shared by the Windows and Linux backends
//! (Windows HID on one, hidraw on the other; the messages are the same).

use crate::aura::{self, AuraState, Color, PowerZones};
use crate::keyboard::LED_COUNT;
use crate::{HwError, LightingDevice, LightingKind};
use hidapi::HidApi;

/// Send `messages` to every Aura interface whose product id is in `pids`.
pub(crate) fn write(api: Option<&mut HidApi>, pids: &[u16], messages: &[&[u8]], feature: bool) -> Result<(), HwError> {
    let api = api.ok_or_else(|| HwError::Io("HID unavailable".into()))?;
    let _ = api.refresh_devices();
    let mut wrote = false;
    let mut denied = false;
    let targets: Vec<_> = api
        .device_list()
        .filter(|d| d.vendor_id() == aura::ASUS_VID && pids.contains(&d.product_id()))
        .filter(|d| d.usage_page() == 0xff31 || d.usage_page() == 0)
        .map(|d| d.path().to_owned())
        .collect();
    for path in targets {
        match api.open_path(&path) {
            Ok(dev) => {
                for m in messages {
                    let r = if feature { dev.send_feature_report(m) } else { dev.write(m).map(|_| ()) };
                    wrote |= r.is_ok();
                }
            }
            Err(e) => denied |= e.to_string().to_lowercase().contains("permission"),
        }
    }
    if wrote {
        Ok(())
    } else if denied {
        Err(HwError::Io(PERMISSION_HINT.into()))
    } else {
        Err(HwError::Io("no lighting controller accepted the message".into()))
    }
}

pub(crate) const PERMISSION_HINT: &str = if cfg!(target_os = "linux") {
    "permission denied: install Ember's udev rule (see the README), then log out and back in"
} else {
    "permission denied"
};

pub(crate) fn set_aura(mut api: Option<&mut HidApi>, s: &AuraState) -> Result<(), HwError> {
    let msg = aura::effect_message(s);
    let seq: [&[u8]; 3] = [&msg, &aura::MESSAGE_SET, &aura::MESSAGE_APPLY];
    let main = write(api.as_deref_mut(), aura::LAPTOP_AURA_PIDS, &seq, false);
    let _ = write(api.as_deref_mut(), aura::REAR_LIGHT_PIDS, &seq, false);
    let _ = write(api, aura::LAPTOP_AURA_PIDS, &[&aura::brightness_message(s.brightness)], true);
    main
}

pub(crate) fn set_power_zones(api: Option<&mut HidApi>, z: &PowerZones) -> Result<(), HwError> {
    write(api, aura::LAPTOP_AURA_PIDS, &[&aura::power_message(z)], false)
}

pub(crate) fn set_per_key(api: Option<&mut HidApi>, frame: &[Color; LED_COUNT]) -> Result<(), HwError> {
    let packets = aura::per_key_packets(frame);
    let refs: Vec<&[u8]> = packets.iter().map(|p| &p[..]).collect();
    write(api, aura::LAPTOP_AURA_PIDS, &refs, true)
}

/// Lighting devices from the laptop maker that are plugged in.
pub(crate) fn devices(api: Option<&HidApi>) -> Vec<LightingDevice> {
    let Some(api) = api else { return vec![] };
    let mut out: Vec<LightingDevice> = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == aura::ASUS_VID) {
        let id = format!("{:04x}", d.product_id());
        if out.iter().any(|x| x.id == id) {
            continue;
        }
        let pid = d.product_id();
        let label = d.product_string().unwrap_or("USB device").trim().to_string();
        let lower = label.to_lowercase();
        let (kind, controllable) = if aura::LAPTOP_AURA_PIDS.contains(&pid) {
            (LightingKind::LaptopKeyboard, true)
        } else if aura::REAR_LIGHT_PIDS.contains(&pid) {
            (LightingKind::RearLight, true)
        } else if lower.contains("mouse") || lower.contains("gladius") || lower.contains("keris") {
            (LightingKind::Mouse, false)
        } else if lower.contains("keyboard") || lower.contains("falchion") || lower.contains("claymore") {
            (LightingKind::Keyboard, false)
        } else if lower.contains("headset") || lower.contains("delta") {
            (LightingKind::Headset, false)
        } else if lower.contains("ssd") || lower.contains("strix arion") || lower.contains("enclosure") {
            (LightingKind::Storage, false)
        } else {
            continue; // not a lighting device we can name
        };
        let name = match kind {
            LightingKind::LaptopKeyboard => "Laptop keyboard, logo & lightbar".to_string(),
            LightingKind::RearLight => "Rear light".to_string(),
            _ => label,
        };
        out.push(LightingDevice { id, name, kind, controllable });
    }
    out
}
