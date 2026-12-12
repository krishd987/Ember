//! A believable fake laptop, used for demo mode and on machines without the ASUS driver.

use super::Backend;
use crate::aura::{AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::system::SystemStats;
use crate::{Fan, HwError, LightingDevice, LightingKind, PerfMode, Sensors};
use std::collections::HashMap;
use std::time::Instant;

pub struct Simulated {
    start: Instant,
    mode: PerfMode,
    curves: HashMap<(PerfMode, Fan), FanCurve>,
    stats: SystemStats,
    cpu_temp: f64,
    gpu_temp: f64,
}

impl Default for Simulated {
    fn default() -> Self {
        Self::new()
    }
}

impl Simulated {
    pub fn new() -> Self {
        Simulated {
            start: Instant::now(),
            mode: PerfMode::Balanced,
            curves: HashMap::new(),
            stats: SystemStats::new(),
            cpu_temp: 52.0,
            gpu_temp: 46.0,
        }
    }

    fn curve(&self, m: PerfMode, f: Fan) -> FanCurve {
        self.curves.get(&(m, f)).cloned().unwrap_or_else(|| {
            let mut c = FanCurve::reference();
            let shift: i16 = match m {
                PerfMode::Silent => -10,
                PerfMode::Balanced => 0,
                PerfMode::Turbo => 15,
            };
            for p in c.points.iter_mut() {
                p.duty = (p.duty as i16 + shift).clamp(0, 100) as u8;
            }
            c
        })
    }
}

impl Backend for Simulated {
    fn kind(&self) -> &'static str {
        "simulated"
    }
    fn product(&self) -> String {
        "Demo laptop".into()
    }
    fn gpu_name(&self) -> Option<String> {
        Some("Demo GPU".into())
    }
    fn stored_mode(&self) -> Option<PerfMode> {
        Some(self.mode)
    }

    fn sensors(&mut self) -> Sensors {
        let t = self.start.elapsed().as_secs_f64();
        let (cpu, freq, ram_used, ram_total, disk_used, disk_total) = self.stats.sample();
        let heat = match self.mode {
            PerfMode::Silent => 0.0,
            PerfMode::Balanced => 6.0,
            PerfMode::Turbo => 14.0,
        };
        // Temperatures drift toward a target driven by real CPU load and the mode.
        let target_cpu = 48.0 + heat + cpu * 0.35 + 4.0 * (t / 7.0).sin();
        let target_gpu = 44.0 + heat * 0.8 + 3.0 * (t / 11.0).sin();
        self.cpu_temp += (target_cpu - self.cpu_temp) * 0.15;
        self.gpu_temp += (target_gpu - self.gpu_temp) * 0.1;
        let cpu_duty = self.curve(self.mode, Fan::Cpu).duty_at(self.cpu_temp);
        let gpu_duty = self.curve(self.mode, Fan::Gpu).duty_at(self.gpu_temp);
        Sensors {
            cpu_temp_c: Some(self.cpu_temp),
            gpu_temp_c: Some(self.gpu_temp),
            cpu_fan_rpm: Some((cpu_duty * 62.0) as u32 / 100 * 100),
            gpu_fan_rpm: Some((gpu_duty * 60.0) as u32 / 100 * 100),
            cpu_usage_pct: cpu,
            cpu_freq_mhz: freq,
            gpu_usage_pct: Some((18.0 + 10.0 * (t / 5.0).sin()).max(0.0)),
            gpu_clock_mhz: Some(1380),
            gpu_mem_clock_mhz: Some(6951),
            gpu_power_w: Some(35.0 + heat),
            sources: crate::readings::SensorSources::SIMULATED,
            ram_used_gb: ram_used,
            ram_total_gb: ram_total,
            disk_used_gb: disk_used,
            disk_total_gb: disk_total,
        }
    }

    fn set_mode(&mut self, m: PerfMode) -> Result<(), HwError> {
        self.mode = m;
        self.curves.retain(|(mode, _), _| *mode != m);
        Ok(())
    }
    fn read_curve(&self, m: PerfMode, f: Fan) -> Result<FanCurve, HwError> {
        Ok(self.curve(m, f))
    }
    fn write_curve(&mut self, f: Fan, c: &FanCurve) -> Result<(), HwError> {
        self.curves.insert((self.mode, f), c.clone());
        Ok(())
    }
    fn set_aura(&mut self, _s: &AuraState) -> Result<(), HwError> {
        Ok(())
    }
    fn set_power_zones(&mut self, _z: &PowerZones) -> Result<(), HwError> {
        Ok(())
    }
    fn set_per_key(&mut self, _frame: &[crate::aura::Color; crate::keyboard::LED_COUNT]) -> Result<(), HwError> {
        Ok(())
    }
    fn lighting_devices(&self) -> Vec<LightingDevice> {
        vec![
            LightingDevice {
                id: "demo-keyboard".into(),
                name: "Laptop keyboard, logo & lightbar".into(),
                kind: LightingKind::LaptopKeyboard,
                controllable: true,
            },
            LightingDevice {
                id: "demo-mouse".into(),
                name: "Demo mouse".into(),
                kind: LightingKind::Mouse,
                controllable: false,
            },
        ]
    }
}
