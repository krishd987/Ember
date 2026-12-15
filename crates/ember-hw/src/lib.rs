//! Ember's hardware layer.
//!
//! [`open`] returns the real backend on Windows (ATKACPI + HID) or Linux
//! (the kernel laptop driver + hidraw), a read-only monitor when neither is
//! present, or the simulator in Demo mode. Writes go
//! through [`Hardware`], which refuses them on unverified models and enforces
//! the fan-curve safety floor.

pub mod aura;
pub mod backend;
pub mod curve;
pub mod keyboard;
pub mod models;
pub mod readings;
pub mod system;

use aura::{AuraState, PowerZones};
use backend::Backend;
use curve::FanCurve;
use models::ModelSupport;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerfMode {
    Silent,
    Balanced,
    Turbo,
}

impl PerfMode {
    pub const ALL: [PerfMode; 3] = [PerfMode::Silent, PerfMode::Balanced, PerfMode::Turbo];
    /// Value the firmware expects for the performance-mode device.
    pub fn acpi_value(self) -> u32 {
        match self {
            PerfMode::Balanced => 0,
            PerfMode::Turbo => 1,
            PerfMode::Silent => 2,
        }
    }
    /// Index used when reading a mode's stored fan curve (the firmware swaps these).
    pub fn curve_slot(self) -> u32 {
        match self {
            PerfMode::Balanced => 0,
            PerfMode::Turbo => 2,
            PerfMode::Silent => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fan {
    Cpu,
    Gpu,
}

/// One snapshot of everything the dashboard shows. `None` = not available on this machine.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Sensors {
    pub cpu_temp_c: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
    pub cpu_usage_pct: f64,
    pub cpu_freq_mhz: Option<u64>,
    pub gpu_usage_pct: Option<f64>,
    pub gpu_clock_mhz: Option<u32>,
    pub gpu_mem_clock_mhz: Option<u32>,
    pub gpu_power_w: Option<f64>,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    pub sources: readings::SensorSources,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub product: String,
    pub cpu_name: String,
    pub gpu_name: Option<String>,
    /// "hardware", "monitor" or "simulated".
    pub backend: &'static str,
    /// "windows", "linux" or "macos".
    pub platform: &'static str,
    pub verified: Option<ModelSupport>,
    pub lighting_devices: Vec<LightingDevice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LightingDevice {
    pub id: String,
    pub name: String,
    pub kind: LightingKind,
    /// Ember knows this device's protocol and may write to it.
    pub controllable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LightingKind {
    LaptopKeyboard,
    RearLight,
    Mouse,
    Keyboard,
    Headset,
    Storage,
    Other,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
pub enum HwError {
    #[error("this laptop model hasn't been verified yet, so Ember only reads from it")]
    NotVerified,
    #[error("this laptop doesn't support {0}")]
    Unsupported(&'static str),
    #[error("the hardware rejected the change ({0})")]
    Rejected(String),
    #[error("{0}")]
    Curve(#[from] curve::CurveError),
    #[error("couldn't reach the hardware: {0}")]
    Io(String),
    #[error("Ember couldn't open the laptop's firmware interface, so it can only show readings")]
    NoFirmware,
}

/// Outcome of a fan-curve write.
#[derive(Debug, Clone, Serialize)]
pub struct CurveWrite {
    pub applied: FanCurve,
    /// The safety floor raised one or more points.
    pub raised_for_safety: bool,
}

pub struct Hardware {
    backend: Box<dyn Backend>,
    support: Option<ModelSupport>,
    factory: HashMap<(PerfMode, Fan), FanCurve>,
    mode: PerfMode,
    custom_curves: bool,
    hot_since: Option<std::time::Instant>,
    layout: Option<keyboard::KeyboardLayout>,
}

/// Open the best available backend.
pub fn open(force_simulated: bool) -> Hardware {
    let backend = backend::detect(force_simulated);
    Hardware::new(backend)
}

impl Hardware {
    pub fn new(backend: Box<dyn Backend>) -> Self {
        let support = models::lookup(&backend.product()).copied();
        let mut factory = HashMap::new();
        for m in PerfMode::ALL {
            for f in [Fan::Cpu, Fan::Gpu] {
                let c = backend.read_curve(m, f).unwrap_or_else(|_| FanCurve::reference());
                factory.insert((m, f), c);
            }
        }
        let mode = backend.stored_mode().unwrap_or(PerfMode::Balanced);
        // The simulator borrows the G732 keyboard so per-key lighting can be tried.
        let layout = if backend.kind() == "simulated" {
            keyboard::layout_for("G732LXS")
        } else {
            keyboard::layout_for(&backend.product())
        };
        Hardware { backend, support, factory, mode, custom_curves: false, hot_since: None, layout }
    }

    pub fn info(&self) -> DeviceInfo {
        DeviceInfo {
            product: self.backend.product(),
            cpu_name: system::cpu_name(),
            gpu_name: self.backend.gpu_name(),
            backend: self.backend.kind(),
            platform: std::env::consts::OS,
            verified: self.support,
            lighting_devices: self.backend.lighting_devices(),
        }
    }

    pub fn can_write(&self) -> bool {
        match self.backend.kind() {
            "simulated" => true,
            "hardware" => self.support.is_some(),
            _ => false,
        }
    }

    fn require(&self, what: &'static str, ok: impl Fn(&ModelSupport) -> bool) -> Result<(), HwError> {
        match self.backend.kind() {
            "simulated" => return Ok(()),
            "hardware" => {}
            _ => return Err(HwError::NoFirmware),
        }
        match &self.support {
            None => Err(HwError::NotVerified),
            Some(s) if !ok(s) => Err(HwError::Unsupported(what)),
            _ => Ok(()),
        }
    }

    pub fn sensors(&mut self) -> Sensors {
        self.backend.sensors()
    }

    pub fn mode(&self) -> PerfMode {
        self.mode
    }

    pub fn set_mode(&mut self, m: PerfMode) -> Result<(), HwError> {
        self.require("performance modes", |s| s.perf_modes)?;
        self.backend.set_mode(m)?;
        self.mode = m;
        // Switching mode restores that mode's factory curves. Some backends
        // (Linux) can only read the active mode's curve, so learn it now.
        for f in [Fan::Cpu, Fan::Gpu] {
            if let Ok(c) = self.backend.read_curve(m, f) {
                self.factory.insert((m, f), c);
            }
        }
        self.custom_curves = false;
        Ok(())
    }

    pub fn factory_curve(&self, m: PerfMode, f: Fan) -> FanCurve {
        self.factory.get(&(m, f)).cloned().unwrap_or_else(FanCurve::reference)
    }

    pub fn current_curve(&self, m: PerfMode, f: Fan) -> FanCurve {
        self.backend.read_curve(m, f).unwrap_or_else(|_| self.factory_curve(m, f))
    }

    /// Validate, apply the safety floor, then write a curve for the active mode.
    pub fn set_curve(&mut self, f: Fan, curve: &FanCurve) -> Result<CurveWrite, HwError> {
        self.require("custom fan curves", |s| s.fan_curves)?;
        curve.validate()?;
        let (safe, raised) = curve.with_safety_floor(&self.factory_curve(self.mode, f));
        self.backend.write_curve(f, &safe)?;
        self.custom_curves = true;
        Ok(CurveWrite { applied: safe, raised_for_safety: raised })
    }

    /// Put the factory curves back by re-applying the current mode.
    pub fn reset_curves(&mut self) -> Result<(), HwError> {
        self.set_mode(self.mode)
    }

    /// Call about once a second. If custom curves are active and either chip
    /// holds the hard limit, factory curves come back. Returns true when it acted.
    pub fn watchdog_tick(&mut self, s: &Sensors) -> bool {
        let hot = [s.cpu_temp_c, s.gpu_temp_c]
            .iter()
            .flatten()
            .any(|t| *t >= curve::HARD_LIMIT_C as f64);
        if !hot || !self.custom_curves {
            self.hot_since = None;
            return false;
        }
        let since = *self.hot_since.get_or_insert_with(std::time::Instant::now);
        if since.elapsed().as_secs() >= curve::HARD_LIMIT_HOLD_S {
            self.hot_since = None;
            return self.reset_curves().is_ok();
        }
        false
    }

    pub fn set_aura(&mut self, s: &AuraState) -> Result<(), HwError> {
        self.require("lighting", |m| m.aura)?;
        self.backend.set_aura(s)
    }

    pub fn set_power_zones(&mut self, z: &PowerZones) -> Result<(), HwError> {
        self.require("lighting", |m| m.aura)?;
        self.backend.set_power_zones(z)
    }

    /// The keyboard's per-key layout, if Ember knows this model.
    pub fn keyboard_layout(&self) -> Option<&keyboard::KeyboardLayout> {
        self.layout.as_ref()
    }

    /// Light each key in `keys` (by key id) with its colour and every other
    /// light with `base`. Replaces any running effect until the next one is set.
    pub fn set_per_key(
        &mut self,
        base: aura::Color,
        keys: &std::collections::BTreeMap<String, aura::Color>,
    ) -> Result<(), HwError> {
        self.require("lighting", |m| m.aura)?;
        let layout = self.layout.as_ref().ok_or(HwError::Unsupported("per-key lighting"))?;
        let f = keyboard::frame(layout, base, keys);
        self.backend.set_per_key(&f)
    }
}
