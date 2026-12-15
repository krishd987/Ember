//! Hardware backends: Windows (ATKACPI), Linux (kernel laptop driver),
//! a read-only monitor and a simulator.

use crate::aura::{AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::{Fan, HwError, LightingDevice, PerfMode, Sensors};

#[cfg(any(windows, target_os = "linux"))]
pub(crate) mod gpu;
#[cfg(any(windows, target_os = "linux"))]
pub(crate) mod hid;
pub mod linux;
pub mod monitor;
pub mod simulated;
#[cfg(windows)]
pub mod windows;

pub trait Backend: Send {
    /// "hardware", "monitor" or "simulated".
    fn kind(&self) -> &'static str;
    /// BIOS product string, e.g. "ROG Strix G732LXS_G732LXS".
    fn product(&self) -> String;
    fn gpu_name(&self) -> Option<String>;
    fn sensors(&mut self) -> Sensors;
    /// The firmware doesn't report the active mode; backends may remember it.
    fn stored_mode(&self) -> Option<PerfMode> {
        None
    }
    fn set_mode(&mut self, m: PerfMode) -> Result<(), HwError>;
    fn read_curve(&self, m: PerfMode, f: Fan) -> Result<FanCurve, HwError>;
    /// Writes a curve for the active mode.
    fn write_curve(&mut self, f: Fan, c: &FanCurve) -> Result<(), HwError>;
    fn set_aura(&mut self, s: &AuraState) -> Result<(), HwError>;
    fn set_power_zones(&mut self, z: &PowerZones) -> Result<(), HwError>;
    /// Show one full per-key colour frame (see `aura::per_key_packets`).
    fn set_per_key(&mut self, frame: &[crate::aura::Color; crate::keyboard::LED_COUNT]) -> Result<(), HwError>;
    fn lighting_devices(&self) -> Vec<LightingDevice>;
}

/// The simulator when asked for (Demo mode), otherwise real hardware. If the
/// firmware interface can't be opened, Ember monitors what it can and says so;
/// it never shows simulated readings as if they were real.
pub fn detect(force_simulated: bool) -> Box<dyn Backend> {
    if force_simulated {
        return Box::new(simulated::Simulated::new());
    }
    #[cfg(windows)]
    let found = windows::WindowsBackend::open().map(|b| Box::new(b) as Box<dyn Backend>);
    #[cfg(target_os = "linux")]
    let found = linux::LinuxBackend::open().map(|b| Box::new(b) as Box<dyn Backend>);
    #[cfg(not(any(windows, target_os = "linux")))]
    let found = None;
    detect_from(found, false)
}

/// The choice `detect` makes, given the hardware backend it found (if any).
pub fn detect_from(found: Option<Box<dyn Backend>>, force_simulated: bool) -> Box<dyn Backend> {
    if force_simulated {
        return Box::new(simulated::Simulated::new());
    }
    found.unwrap_or_else(|| Box::new(monitor::Monitor::new()))
}
