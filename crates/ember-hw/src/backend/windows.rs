//! Real hardware on Windows: the ATKACPI driver for sensors, modes and fan
//! curves; Aura HID for lighting; NVML for NVIDIA GPU stats.

use super::Backend;
use crate::aura::{self, AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::system::SystemStats;
use crate::{readings, Fan, HwError, LightingDevice, LightingKind, PerfMode, Sensors};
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

pub(crate) fn bios_product() -> String {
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

/// NVIDIA GPU readings through the graphics driver (NVML), when present.
pub(crate) struct GpuStats {
    nvml: Option<nvml_wrapper::Nvml>,
}

impl GpuStats {
    pub(crate) fn open() -> Self {
        GpuStats { nvml: nvml_wrapper::Nvml::init().ok() }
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

/// The hottest Windows thermal zone, in Kelvin, from performance counters.
pub(crate) fn thermal_zone_kelvin() -> Option<f64> {
    use windows_sys::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    };
    const PDH_MORE_DATA: u32 = 0x8000_07D2;
    let path = wide(r"\Thermal Zone Information(*)\Temperature");
    unsafe {
        let mut query = std::mem::zeroed();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
            return None;
        }
        let mut counter = std::mem::zeroed();
        let mut best: Option<f64> = None;
        if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) == 0 && PdhCollectQueryData(query) == 0 {
            let (mut size, mut count) = (0u32, 0u32);
            let rc = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, null_mut());
            if rc == PDH_MORE_DATA && size > 0 {
                let items = (size as usize).div_ceil(std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>());
                let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity(items);
                if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, buf.as_mut_ptr()) == 0 {
                    buf.set_len(count as usize);
                    for item in &buf {
                        if item.FmtValue.CStatus == 0 {
                            let k = item.FmtValue.Anonymous.doubleValue;
                            best = Some(best.map_or(k, |b: f64| b.max(k)));
                        }
                    }
                }
            }
        }
        PdhCloseQuery(query);
        best
    }
}

pub struct WindowsBackend {
    acpi: Acpi,
    product: String,
    stats: SystemStats,
    gpu: GpuStats,
    hid: Option<hidapi::HidApi>,
}

impl WindowsBackend {
    pub fn open() -> Option<Self> {
        let acpi = Acpi::open()?;
        Some(WindowsBackend {
            acpi,
            product: bios_product(),
            stats: SystemStats::new(),
            gpu: GpuStats::open(),
            hid: hidapi::HidApi::new().ok(),
        })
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
        self.gpu.name()
    }

    fn sensors(&mut self) -> Sensors {
        let (cpu, freq, ram_used, ram_total, disk_used, disk_total) = self.stats.sample();
        let mut s = Sensors {
            cpu_fan_rpm: readings::fan_rpm(self.acpi.get(CPU_FAN)),
            gpu_fan_rpm: readings::fan_rpm(self.acpi.get(GPU_FAN)),
            cpu_usage_pct: cpu,
            cpu_freq_mhz: freq,
            ram_used_gb: ram_used,
            ram_total_gb: ram_total,
            disk_used_gb: disk_used,
            disk_total_gb: disk_total,
            ..Sensors::default()
        };
        if s.cpu_fan_rpm.is_some() || s.gpu_fan_rpm.is_some() {
            s.sources.fans = readings::Source::Firmware;
        }
        let firmware_cpu = self.acpi.get(TEMP_CPU);
        let zone = if readings::firmware_temp(firmware_cpu).is_none() { thermal_zone_kelvin() } else { None };
        let (t, src) = readings::cpu_temp(firmware_cpu, zone);
        s.cpu_temp_c = t;
        s.sources.cpu_temp = src;
        self.gpu.fill(&mut s, self.acpi.get(TEMP_GPU));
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

    fn set_per_key(&mut self, frame: &[aura::Color; crate::keyboard::LED_COUNT]) -> Result<(), HwError> {
        let packets = aura::per_key_packets(frame);
        let refs: Vec<&[u8]> = packets.iter().map(|p| &p[..]).collect();
        self.hid_write(aura::LAPTOP_AURA_PIDS, &refs, true)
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
