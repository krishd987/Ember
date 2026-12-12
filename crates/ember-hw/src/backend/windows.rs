//! Real hardware on Windows: the ATKACPI driver for sensors, modes and fan
//! curves; Aura HID for lighting; NVML for NVIDIA GPU stats.

use super::Backend;
use crate::aura::{self, AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::system::SystemStats;
use crate::{Fan, HwError, LightingDevice, LightingKind, PerfMode, Sensors};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows_sys::Win32::System::IO::DeviceIoControl;

const CONTROL_CODE: u32 = 0x0022_240C;
const DSTS: u32 = 0x5354_5344;
const DEVS: u32 = 0x5356_4544;

const CPU_FAN: u32 = 0x0011_0013;
const GPU_FAN: u32 = 0x0011_0014;
const PERFORMANCE_MODE: u32 = 0x0012_0075;
const CPU_FAN_CURVE: u32 = 0x0011_0024;
const GPU_FAN_CURVE: u32 = 0x0011_0025;
const TEMP_CPU: u32 = 0x0012_0094;
const TEMP_GPU: u32 = 0x0012_0097;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Acpi(HANDLE);
// The handle is only used from behind the Hardware mutex.
unsafe impl Send for Acpi {}

impl Drop for Acpi {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Acpi {
    fn open() -> Option<Acpi> {
        let path = wide(r"\\.\ATKACPI");
        let h = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null_mut(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            None
        } else {
            Some(Acpi(h))
        }
    }

    fn call(&self, method: u32, args: &[u8]) -> Result<[u8; 16], HwError> {
        let mut buf = Vec::with_capacity(8 + args.len());
        buf.extend_from_slice(&method.to_le_bytes());
        buf.extend_from_slice(&(args.len() as u32).to_le_bytes());
        buf.extend_from_slice(args);
        let mut out = [0u8; 16];
        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                CONTROL_CODE,
                buf.as_ptr() as *const c_void,
                buf.len() as u32,
                out.as_mut_ptr() as *mut c_void,
                out.len() as u32,
                &mut returned,
                null_mut(),
            )
        };
        if ok == 0 {
            return Err(HwError::Io(std::io::Error::last_os_error().to_string()));
        }
        Ok(out)
    }

    fn args(id: u32, status: u32) -> [u8; 8] {
        let mut a = [0u8; 8];
        a[..4].copy_from_slice(&id.to_le_bytes());
        a[4..].copy_from_slice(&status.to_le_bytes());
        a
    }

    fn get(&self, id: u32) -> Option<i32> {
        let out = self.call(DSTS, &Self::args(id, 0)).ok()?;
        Some(i32::from_le_bytes([out[0], out[1], out[2], out[3]]) - 65536)
    }

    fn get_buffer(&self, id: u32, status: u32) -> Option<[u8; 16]> {
        self.call(DSTS, &Self::args(id, status)).ok()
    }

    fn set(&self, id: u32, status: u32) -> Result<(), HwError> {
        let out = self.call(DEVS, &Self::args(id, status))?;
        Self::check(out)
    }

    fn set_bytes(&self, id: u32, params: &[u8]) -> Result<(), HwError> {
        let mut a = id.to_le_bytes().to_vec();
        a.extend_from_slice(params);
        let out = self.call(DEVS, &a)?;
        Self::check(out)
    }

    fn check(out: [u8; 16]) -> Result<(), HwError> {
        match i32::from_le_bytes([out[0], out[1], out[2], out[3]]) {
            1 => Ok(()),
            code => Err(HwError::Rejected(format!("code {code}"))),
        }
    }
}

fn bios_product() -> String {
    let key = wide(r"HARDWARE\DESCRIPTION\System\BIOS");
    let name = wide("SystemProductName");
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
        )
    };
    if rc != 0 {
        return "Unknown laptop".into();
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub struct WindowsBackend {
    acpi: Acpi,
    product: String,
    stats: SystemStats,
    nvml: Option<nvml_wrapper::Nvml>,
    hid: Option<hidapi::HidApi>,
}

impl WindowsBackend {
    pub fn open() -> Option<Self> {
        let acpi = Acpi::open()?;
        Some(WindowsBackend {
            acpi,
            product: bios_product(),
            stats: SystemStats::new(),
            nvml: nvml_wrapper::Nvml::init().ok(),
            hid: hidapi::HidApi::new().ok(),
        })
    }

    fn fan_rpm(&self, id: u32) -> Option<u32> {
        let raw = self.acpi.get(id)?;
        let fan = raw & 0xffff;
        if fan > 120 || (fan == 0 && raw < 0) {
            None
        } else {
            Some(fan as u32 * 100)
        }
    }

    fn temp(&self, id: u32) -> Option<f64> {
        self.acpi.get(id).filter(|t| (1..=120).contains(t)).map(|t| t as f64)
    }

    /// Send `messages` to every Aura interface whose product id is in `pids`.
    fn hid_write(&mut self, pids: &[u16], messages: &[&[u8]], feature: bool) -> Result<(), HwError> {
        let api = self.hid.as_mut().ok_or_else(|| HwError::Io("HID unavailable".into()))?;
        let _ = api.refresh_devices();
        let mut wrote = false;
        let targets: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == aura::ASUS_VID && pids.contains(&d.product_id()))
            .filter(|d| d.usage_page() == 0xff31 || d.usage_page() == 0)
            .map(|d| d.path().to_owned())
            .collect();
        for path in targets {
            if let Ok(dev) = api.open_path(&path) {
                for m in messages {
                    let r = if feature { dev.send_feature_report(m) } else { dev.write(m).map(|_| ()) };
                    wrote |= r.is_ok();
                }
            }
        }
        if wrote {
            Ok(())
        } else {
            Err(HwError::Io("no lighting controller accepted the message".into()))
        }
    }
}

impl Backend for WindowsBackend {
    fn kind(&self) -> &'static str {
        "hardware"
    }
    fn product(&self) -> String {
        self.product.clone()
    }
    fn gpu_name(&self) -> Option<String> {
        self.nvml.as_ref()?.device_by_index(0).ok()?.name().ok()
    }

    fn sensors(&mut self) -> Sensors {
        let (cpu, freq, ram_used, ram_total, disk_used, disk_total) = self.stats.sample();
        let mut s = Sensors {
            cpu_temp_c: self.temp(TEMP_CPU),
            gpu_temp_c: None,
            cpu_fan_rpm: self.fan_rpm(CPU_FAN),
            gpu_fan_rpm: self.fan_rpm(GPU_FAN),
            cpu_usage_pct: cpu,
            cpu_freq_mhz: freq,
            ram_used_gb: ram_used,
            ram_total_gb: ram_total,
            disk_used_gb: disk_used,
            disk_total_gb: disk_total,
            ..Sensors::default()
        };
        if let Some(gpu) = self.nvml.as_ref().and_then(|n| n.device_by_index(0).ok()) {
            use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
            s.gpu_temp_c = gpu.temperature(TemperatureSensor::Gpu).ok().map(|t| t as f64);
            s.gpu_usage_pct = gpu.utilization_rates().ok().map(|u| u.gpu as f64);
            s.gpu_clock_mhz = gpu.clock_info(Clock::Graphics).ok();
            s.gpu_mem_clock_mhz = gpu.clock_info(Clock::Memory).ok();
            s.gpu_power_w = gpu.power_usage().ok().map(|mw| mw as f64 / 1000.0);
        }
        if s.gpu_temp_c.is_none() {
            s.gpu_temp_c = self.temp(TEMP_GPU);
        }
        s
    }

    fn set_mode(&mut self, m: PerfMode) -> Result<(), HwError> {
        self.acpi.set(PERFORMANCE_MODE, m.acpi_value())
    }

    fn read_curve(&self, m: PerfMode, f: Fan) -> Result<FanCurve, HwError> {
        let id = match f {
            Fan::Cpu => CPU_FAN_CURVE,
            Fan::Gpu => GPU_FAN_CURVE,
        };
        let b = self.acpi.get_buffer(id, m.curve_slot()).ok_or_else(|| HwError::Io("curve read failed".into()))?;
        Ok(FanCurve::from_bytes(&b)?)
    }

    fn write_curve(&mut self, f: Fan, c: &FanCurve) -> Result<(), HwError> {
        let id = match f {
            Fan::Cpu => CPU_FAN_CURVE,
            Fan::Gpu => GPU_FAN_CURVE,
        };
        self.acpi.set_bytes(id, &c.to_bytes())
    }

    fn set_aura(&mut self, s: &AuraState) -> Result<(), HwError> {
        let msg = aura::effect_message(s);
        let main = self.hid_write(aura::LAPTOP_AURA_PIDS, &[&msg, &aura::MESSAGE_SET, &aura::MESSAGE_APPLY], false);
        let _ = self.hid_write(aura::REAR_LIGHT_PIDS, &[&msg, &aura::MESSAGE_SET, &aura::MESSAGE_APPLY], false);
        let _ = self.hid_write(aura::LAPTOP_AURA_PIDS, &[&aura::brightness_message(s.brightness)], true);
        main
    }

    fn set_power_zones(&mut self, z: &PowerZones) -> Result<(), HwError> {
        self.hid_write(aura::LAPTOP_AURA_PIDS, &[&aura::power_message(z)], false)
    }

    fn lighting_devices(&self) -> Vec<LightingDevice> {
        let Some(api) = self.hid.as_ref() else { return vec![] };
        let mut out: Vec<LightingDevice> = Vec::new();
        for d in api.device_list().filter(|d| d.vendor_id() == aura::ASUS_VID) {
            let id = format!("{:04x}", d.product_id());
            if out.iter().any(|x| x.id == id) {
                continue;
            }
            let pid = d.product_id();
            let label = d.product_string().unwrap_or("ASUS device").trim().to_string();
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
}
