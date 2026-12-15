//! Read-only fallback when the laptop's firmware interface can't be opened:
//! system readings, CPU temperature and the GPU driver only. Every write is refused.

use super::Backend;
use crate::aura::{AuraState, Color, PowerZones};
use crate::curve::FanCurve;
use crate::keyboard::LED_COUNT;
use crate::system::SystemStats;
use crate::{Fan, HwError, LightingDevice, PerfMode, Sensors};

pub struct Monitor {
    stats: SystemStats,
    product: String,
    #[cfg(any(windows, target_os = "linux"))]
    gpu: super::gpu::GpuStats,
}

impl Monitor {
    pub fn new() -> Self {
        Monitor {
            stats: SystemStats::new(),
            #[cfg(windows)]
            product: super::windows::bios_product(),
            #[cfg(not(windows))]
            product: super::linux::product_at(std::path::Path::new("/")),
            #[cfg(any(windows, target_os = "linux"))]
            gpu: super::gpu::GpuStats::open(),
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
        #[cfg(any(windows, target_os = "linux"))]
        return self.gpu.name();
        #[cfg(not(any(windows, target_os = "linux")))]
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
        #[cfg(target_os = "linux")]
        {
            s.cpu_temp_c = super::linux::cpu_temp_at(std::path::Path::new("/"));
            if s.cpu_temp_c.is_some() {
                s.sources.cpu_temp = crate::readings::Source::Kernel;
            }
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
