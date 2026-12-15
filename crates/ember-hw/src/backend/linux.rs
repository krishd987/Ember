//! Real hardware on Linux, through the kernel's laptop driver (asus-nb-wmi):
//! performance mode in sysfs, fan speeds and custom fan curves in hwmon,
//! lighting over hidraw and NVIDIA stats through NVML.
//!
//! Every path is read relative to a root so tests can use a fake /sys tree.
//! The file I/O itself is plain std and builds on every OS; only lighting and
//! NVML need Linux.

use super::Backend;
use crate::aura::{AuraState, Color, PowerZones};
use crate::curve::{CurvePoint, FanCurve};
use crate::keyboard::LED_COUNT;
use crate::system::SystemStats;
use crate::{readings, Fan, HwError, LightingDevice, PerfMode, Sensors};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const PLATFORM: &str = "sys/devices/platform/asus-nb-wmi";
const POLICY: &str = "sys/devices/platform/asus-nb-wmi/throttle_thermal_policy";
const PROFILE: &str = "sys/firmware/acpi/platform_profile";
const PRODUCT: &str = "sys/class/dmi/id/product_name";

fn read(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn read_num(p: &Path) -> Option<i64> {
    read(p)?.parse().ok()
}

fn write(p: &Path, v: &str) -> Result<(), HwError> {
    fs::write(p, v).map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied => HwError::Io(PERMISSION_HINT.into()),
        _ => HwError::Io(format!("{}: {e}", p.display())),
    })
}

const PERMISSION_HINT: &str =
    "permission denied: install Ember's udev rule (see the README), then reboot or reload udev";

/// hwmon devices under `root`, with their `name`.
fn hwmons(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(dir) = fs::read_dir(root.join("sys/class/hwmon")) else { return vec![] };
    let mut out: Vec<_> = dir
        .flatten()
        .filter_map(|e| Some((read(&e.path().join("name"))?, e.path())))
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn hwmon(root: &Path, name: &str) -> Option<PathBuf> {
    hwmons(root).into_iter().find(|(n, _)| n == name).map(|(_, p)| p)
}

fn milli_c(v: i64) -> Option<f64> {
    let t = (v as f64 / 100.0).round() / 10.0;
    (t > 1.0 && t < 125.0).then_some(t)
}

/// The laptop's model string from DMI, as the firmware reports it.
pub fn product_at(root: &Path) -> String {
    read(&root.join(PRODUCT)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Unknown laptop".into())
}

/// CPU package temperature in °C: the coretemp/k10temp driver, then the
/// package thermal zone, then the hottest thermal zone.
pub fn cpu_temp_at(root: &Path) -> Option<f64> {
    for (name, dir) in hwmons(root) {
        let wanted: &[&str] = match name.as_str() {
            "coretemp" => &["Package id 0"],
            "k10temp" | "zenpower" => &["Tctl", "Tdie"],
            _ => continue,
        };
        for i in 1..=64 {
            let label = read(&dir.join(format!("temp{i}_label")));
            if label.as_deref().is_some_and(|l| wanted.contains(&l)) {
                if let Some(t) = read_num(&dir.join(format!("temp{i}_input"))).and_then(milli_c) {
                    return Some(t);
                }
            }
        }
    }
    let Ok(dir) = fs::read_dir(root.join("sys/class/thermal")) else { return None };
    let zones: Vec<(String, f64)> = dir
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone"))
        .filter_map(|e| Some((read(&e.path().join("type"))?, read_num(&e.path().join("temp")).and_then(milli_c)?)))
        .collect();
    zones
        .iter()
        .find(|(t, _)| t == "x86_pkg_temp")
        .map(|(_, v)| *v)
        .or_else(|| zones.iter().map(|(_, v)| *v).reduce(f64::max))
}

fn pwm_index(f: Fan) -> u8 {
    match f {
        Fan::Cpu => 1,
        Fan::Gpu => 2,
    }
}

fn profile_name(m: PerfMode) -> &'static str {
    match m {
        PerfMode::Silent => "quiet",
        PerfMode::Balanced => "balanced",
        PerfMode::Turbo => "performance",
    }
}

pub struct LinuxBackend {
    root: PathBuf,
    product: String,
    stats: SystemStats,
    #[cfg(target_os = "linux")]
    gpu: super::gpu::GpuStats,
    #[cfg(target_os = "linux")]
    hid: Option<hidapi::HidApi>,
}

impl LinuxBackend {
    /// The live system.
    pub fn open() -> Option<Self> {
        Self::open_at(Path::new("/"))
    }

    /// The laptop driver under `root`, if it's loaded.
    pub fn open_at(root: &Path) -> Option<Self> {
        if !root.join(PLATFORM).is_dir() {
            return None;
        }
        #[cfg(target_os = "linux")]
        let live = root == Path::new("/");
        Some(LinuxBackend {
            root: root.to_path_buf(),
            product: product_at(root),
            stats: SystemStats::new(),
            #[cfg(target_os = "linux")]
            gpu: if live { super::gpu::GpuStats::open() } else { super::gpu::GpuStats::none() },
            #[cfg(target_os = "linux")]
            hid: if live { hidapi::HidApi::new().ok() } else { None },
        })
    }

    fn policy(&self) -> PathBuf {
        self.root.join(POLICY)
    }

    fn curve_dir(&self) -> Result<PathBuf, HwError> {
        hwmon(&self.root, "asus_custom_fan_curve").ok_or(HwError::Unsupported("custom fan curves"))
    }

    fn active_mode(&self) -> Option<PerfMode> {
        if let Some(v) = read_num(&self.policy()) {
            return PerfMode::ALL.into_iter().find(|m| m.acpi_value() as i64 == v);
        }
        let p = read(&self.root.join(PROFILE))?;
        PerfMode::ALL.into_iter().find(|m| profile_name(*m) == p)
    }
}

impl Backend for LinuxBackend {
    fn kind(&self) -> &'static str {
        "hardware"
    }
    fn product(&self) -> String {
        self.product.clone()
    }
    fn gpu_name(&self) -> Option<String> {
        #[cfg(target_os = "linux")]
        return self.gpu.name();
        #[cfg(not(target_os = "linux"))]
        None
    }

    fn sensors(&mut self) -> Sensors {
        let (cpu, freq, ram_used, ram_total, disk_used, disk_total) = self.stats.sample();
        let mut s = Sensors {
            cpu_usage_pct: cpu,
            cpu_freq_mhz: freq,
            ram_used_gb: ram_used,
            ram_total_gb: ram_total,
            disk_used_gb: disk_used,
            disk_total_gb: disk_total,
            ..Sensors::default()
        };
        if let Some(dir) = hwmon(&self.root, "asus") {
            let rpm = |i: u8| read_num(&dir.join(format!("fan{i}_input"))).filter(|v| (0..=12_000).contains(v)).map(|v| v as u32);
            s.cpu_fan_rpm = rpm(1);
            s.gpu_fan_rpm = rpm(2);
            if s.cpu_fan_rpm.is_some() || s.gpu_fan_rpm.is_some() {
                s.sources.fans = readings::Source::Kernel;
            }
        }
        s.cpu_temp_c = cpu_temp_at(&self.root);
        if s.cpu_temp_c.is_some() {
            s.sources.cpu_temp = readings::Source::Kernel;
        }
        #[cfg(target_os = "linux")]
        self.gpu.fill(&mut s, None);
        s
    }

    fn stored_mode(&self) -> Option<PerfMode> {
        self.active_mode()
    }

    fn set_mode(&mut self, m: PerfMode) -> Result<(), HwError> {
        if self.policy().exists() {
            return write(&self.policy(), &m.acpi_value().to_string());
        }
        let profile = self.root.join(PROFILE);
        if profile.exists() {
            return write(&profile, profile_name(m));
        }
        Err(HwError::Unsupported("performance modes"))
    }

    /// The kernel only exposes the active mode's curve, so other modes are an error.
    fn read_curve(&self, m: PerfMode, f: Fan) -> Result<FanCurve, HwError> {
        if self.active_mode() != Some(m) {
            return Err(HwError::Unsupported("reading another mode's fan curve"));
        }
        let dir = self.curve_dir()?;
        let n = pwm_index(f);
        let mut points = [CurvePoint { temp_c: 0, duty: 0 }; 8];
        for (i, p) in points.iter_mut().enumerate() {
            let point = |what: &str| read_num(&dir.join(format!("pwm{n}_auto_point{}_{what}", i + 1)));
            let (t, pwm) = point("temp").zip(point("pwm")).ok_or_else(|| HwError::Io("curve read failed".into()))?;
            p.temp_c = t.clamp(0, 255) as u8;
            p.duty = ((pwm.clamp(0, 255) as f64) * 100.0 / 255.0).round() as u8;
        }
        if points.iter().all(|p| p.temp_c == 0) {
            return Err(crate::curve::CurveError::Malformed.into());
        }
        Ok(FanCurve { points })
    }

    fn write_curve(&mut self, f: Fan, c: &FanCurve) -> Result<(), HwError> {
        let dir = self.curve_dir()?;
        let n = pwm_index(f);
        for (i, p) in c.points.iter().enumerate() {
            let pwm = (p.duty.min(100) as f64 * 255.0 / 100.0).round() as u32;
            write(&dir.join(format!("pwm{n}_auto_point{}_temp", i + 1)), &p.temp_c.to_string())?;
            write(&dir.join(format!("pwm{n}_auto_point{}_pwm", i + 1)), &pwm.to_string())?;
        }
        write(&dir.join(format!("pwm{n}_enable")), "1")
    }

    #[cfg(target_os = "linux")]
    fn set_aura(&mut self, s: &AuraState) -> Result<(), HwError> {
        super::hid::set_aura(self.hid.as_mut(), s)
    }
    #[cfg(target_os = "linux")]
    fn set_power_zones(&mut self, z: &PowerZones) -> Result<(), HwError> {
        super::hid::set_power_zones(self.hid.as_mut(), z)
    }
    #[cfg(target_os = "linux")]
    fn set_per_key(&mut self, frame: &[Color; LED_COUNT]) -> Result<(), HwError> {
        super::hid::set_per_key(self.hid.as_mut(), frame)
    }
    #[cfg(target_os = "linux")]
    fn lighting_devices(&self) -> Vec<LightingDevice> {
        super::hid::devices(self.hid.as_ref())
    }

    #[cfg(not(target_os = "linux"))]
    fn set_aura(&mut self, _: &AuraState) -> Result<(), HwError> {
        Err(HwError::Unsupported("lighting"))
    }
    #[cfg(not(target_os = "linux"))]
    fn set_power_zones(&mut self, _: &PowerZones) -> Result<(), HwError> {
        Err(HwError::Unsupported("lighting"))
    }
    #[cfg(not(target_os = "linux"))]
    fn set_per_key(&mut self, _: &[Color; LED_COUNT]) -> Result<(), HwError> {
        Err(HwError::Unsupported("lighting"))
    }
    #[cfg(not(target_os = "linux"))]
    fn lighting_devices(&self) -> Vec<LightingDevice> {
        vec![]
    }
}
