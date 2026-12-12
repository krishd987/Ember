//! Hardware backends: the real Windows one and a simulator.

use crate::aura::{AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::{Fan, HwError, LightingDevice, PerfMode, Sensors};

pub mod simulated;
#[cfg(windows)]
pub mod windows;

pub trait Backend: Send {
    /// "hardware" or "simulated".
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
    fn lighting_devices(&self) -> Vec<LightingDevice>;
}

/// Real hardware when available, otherwise the simulator.
pub fn detect(force_simulated: bool) -> Box<dyn Backend> {
    #[cfg(windows)]
    if !force_simulated {
        if let Some(b) = windows::WindowsBackend::open() {
            return Box::new(b);
        }
    }
    let _ = force_simulated;
    Box::new(simulated::Simulated::new())
}
