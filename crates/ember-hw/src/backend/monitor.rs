//! Read-only fallback when the firmware interface can't be opened: system
//! readings (and the GPU driver on Windows) only. Every write is refused.

use super::Backend;
use crate::aura::{AuraState, Color, PowerZones};
use crate::curve::FanCurve;
use crate::keyboard::LED_COUNT;
use crate::system::SystemStats;
use crate::{Fan, HwError, LightingDevice, PerfMode, Sensors};

pub struct Monitor {
    stats: SystemStats,
    product: String,
    #[cfg(windows)]
    gpu: super::windows::GpuStats,
}

impl Monitor {
    pub fn new() -> Self {
        Monitor {
            stats: SystemStats::new(),
            #[cfg(windows)]
            product: super::windows::bios_product(),
            #[cfg(not(windows))]
            product: "Unknown laptop".into(),
            #[cfg(windows)]
            gpu: super::windows::GpuStats::open(),
        }
    }
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new()
    }
}

impl Backend for Monitor {
    fn kind(&self) -> &'static str {
        "monitor"
    }
    fn product(&self) -> String {
        self.product.clone()
    }
    fn gpu_name(&self) -> Option<String> {
        #[cfg(windows)]
        return self.gpu.name();
        #[cfg(not(windows))]
        None
    }
    fn sensors(&mut self) -> Sensors {
        let (cpu, freq, ram_used, ram_total, disk_used, disk_total) = self.stats.sample();
        #[allow(unused_mut)]
        let mut s = Sensors {
            cpu_usage_pct: cpu,
            cpu_freq_mhz: freq,
            ram_used_gb: ram_used,
            ram_total_gb: ram_total,
            disk_used_gb: disk_used,
            disk_total_gb: disk_total,
            ..Sensors::default()
        };
        #[cfg(windows)]
        {
            let (t, src) = crate::readings::cpu_temp(None, super::windows::thermal_zone_kelvin());
            s.cpu_temp_c = t;
            s.sources.cpu_temp = src;
            self.gpu.fill(&mut s, None);
        }
        s
    }
    fn set_mode(&mut self, _: PerfMode) -> Result<(), HwError> {
        Err(HwError::NoFirmware)
    }
    fn read_curve(&self, _: PerfMode, _: Fan) -> Result<FanCurve, HwError> {
        Err(HwError::NoFirmware)
    }
    fn write_curve(&mut self, _: Fan, _: &FanCurve) -> Result<(), HwError> {
        Err(HwError::NoFirmware)
    }
    fn set_aura(&mut self, _: &AuraState) -> Result<(), HwError> {
        Err(HwError::NoFirmware)
    }
    fn set_power_zones(&mut self, _: &PowerZones) -> Result<(), HwError> {
        Err(HwError::NoFirmware)
    }
    fn set_per_key(&mut self, _: &[Color; LED_COUNT]) -> Result<(), HwError> {
        Err(HwError::NoFirmware)
    }
    fn lighting_devices(&self) -> Vec<LightingDevice> {
        vec![]
    }
}
