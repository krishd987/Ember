//! Validating raw sensor values and choosing between sources. Each reading
//! carries where it came from, so Ember can show it instead of guessing.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The laptop's firmware interface (ATKACPI on Windows).
    Firmware,
    /// The graphics driver (NVML).
    GpuDriver,
    /// Windows performance counters (thermal zone).
    Windows,
    /// Linux kernel drivers (hwmon, thermal zones).
    Kernel,
    /// The simulated laptop (Demo mode).
    Simulated,
    /// No source gave a usable value.
    #[default]
    Missing,
}

fn plausible(t: f64) -> bool {
    t > 1.0 && t < 125.0
}

/// Fan speed from a firmware value: the low word is hundreds of rpm.
pub fn fan_rpm(raw: Option<i32>) -> Option<u32> {
    let raw = raw?;
    let fan = raw & 0xffff;
    if fan > 120 || (fan == 0 && raw < 0) {
        None
    } else {
        Some(fan as u32 * 100)
    }
}

/// A firmware temperature in °C, if plausible.
pub fn firmware_temp(raw: Option<i32>) -> Option<f64> {
    raw.map(f64::from).filter(|t| plausible(*t))
}

/// CPU temperature: firmware first, then the Windows thermal zone (Kelvin).
pub fn cpu_temp(firmware: Option<i32>, thermal_zone_kelvin: Option<f64>) -> (Option<f64>, Source) {
    if let Some(t) = firmware_temp(firmware) {
        return (Some(t), Source::Firmware);
    }
    match thermal_zone_kelvin.map(|k| ((k - 273.15) * 10.0).round() / 10.0).filter(|t| plausible(*t)) {
        Some(t) => (Some(t), Source::Windows),
        None => (None, Source::Missing),
    }
}

/// GPU temperature: the graphics driver first, then firmware.
pub fn gpu_temp(driver: Option<f64>, firmware: Option<i32>) -> (Option<f64>, Source) {
    if let Some(t) = driver.filter(|t| plausible(*t)) {
        return (Some(t), Source::GpuDriver);
    }
    match firmware_temp(firmware) {
        Some(t) => (Some(t), Source::Firmware),
        None => (None, Source::Missing),
    }
}

/// Where each group of readings came from in one snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub struct SensorSources {
    pub cpu_temp: Source,
    pub gpu_temp: Source,
    pub fans: Source,
    pub gpu_stats: Source,
}

impl SensorSources {
    pub const SIMULATED: SensorSources = SensorSources {
        cpu_temp: Source::Simulated,
        gpu_temp: Source::Simulated,
        fans: Source::Simulated,
        gpu_stats: Source::Simulated,
    };
}
