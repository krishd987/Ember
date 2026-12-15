//! NVIDIA GPU readings through the graphics driver (NVML), on Windows and Linux.

use crate::{readings, Sensors};

pub(crate) struct GpuStats {
    nvml: Option<nvml_wrapper::Nvml>,
}

impl GpuStats {
    pub(crate) fn open() -> Self {
        GpuStats { nvml: nvml_wrapper::Nvml::init().ok() }
    }

    /// No driver (used for fake /sys trees in tests).
    #[allow(dead_code)]
    pub(crate) fn none() -> Self {
        GpuStats { nvml: None }
    }

    pub(crate) fn name(&self) -> Option<String> {
        self.nvml.as_ref()?.device_by_index(0).ok()?.name().ok()
    }

    /// Fill the GPU fields of `s`; `firmware_temp` is the fallback temperature.
    pub(crate) fn fill(&self, s: &mut Sensors, firmware_temp: Option<i32>) {
        let mut driver_temp = None;
        if let Some(gpu) = self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()) {
            use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
            driver_temp = gpu.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f64);
            s.gpu_usage_pct = gpu.utilization_rates().ok().map(|u| u.gpu as f64);
            s.gpu_clock_mhz = gpu.clock_info(Clock::Graphics).ok();
            s.gpu_mem_clock_mhz = gpu.clock_info(Clock::Memory).ok();
            s.gpu_power_w = gpu.power_usage().ok().map(|mw| mw as f64 / 1000.0);
            if s.gpu_usage_pct.is_some() || s.gpu_clock_mhz.is_some() {
                s.sources.gpu_stats = readings::Source::GpuDriver;
            }
        }
        let (t, src) = readings::gpu_temp(driver_temp, firmware_temp);
        s.gpu_temp_c = t;
        s.sources.gpu_temp = src;
    }
}
