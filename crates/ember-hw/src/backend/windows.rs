//! Real hardware on Windows: the ATKACPI driver for sensors, modes and fan
//! curves; Aura HID for lighting; NVML for NVIDIA GPU stats.

use super::Backend;
use crate::aura::{self, AuraState, PowerZones};
use crate::curve::FanCurve;
use crate::system::SystemStats;
use super::gpu::GpuStats;
use crate::{readings, Fan, HwError, LightingDevice, PerfMode, Sensors};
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
        super::hid::set_aura(self.hid.as_mut(), s)
    }

    fn set_power_zones(&mut self, z: &PowerZones) -> Result<(), HwError> {
        super::hid::set_power_zones(self.hid.as_mut(), z)
    }

    fn set_per_key(&mut self, frame: &[aura::Color; crate::keyboard::LED_COUNT]) -> Result<(), HwError> {
        super::hid::set_per_key(self.hid.as_mut(), frame)
    }

    fn lighting_devices(&self) -> Vec<LightingDevice> {
        super::hid::devices(self.hid.as_ref())
    }
}
