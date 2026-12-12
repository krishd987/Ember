//! Choosing and validating sensor readings. Raw-value rules follow the
//! firmware interface as documented by the protocol references.
use ember_hw::readings::{cpu_temp, fan_rpm, gpu_temp, Source};

#[test]
fn fan_speed_comes_from_the_low_word_in_hundreds_of_rpm() {
    assert_eq!(fan_rpm(Some(30)), Some(3000));
    assert_eq!(fan_rpm(Some(0x0003_0020)), Some(3200));
    assert_eq!(fan_rpm(Some(0)), Some(0), "a stopped fan is a real reading");
    assert_eq!(fan_rpm(Some(-65536)), None, "device not present");
    assert_eq!(fan_rpm(Some(-1)), None, "0xFFFF is out of range");
    assert_eq!(fan_rpm(None), None);
}

#[test]
fn cpu_temperature_prefers_firmware_then_windows_thermal_zone() {
    assert_eq!(cpu_temp(Some(61), Some(330.0)), (Some(61.0), Source::Firmware));
    assert_eq!(cpu_temp(Some(-65536), Some(328.15)), (Some(55.0), Source::Windows));
    assert_eq!(cpu_temp(None, Some(20.0)), (None, Source::Missing), "20 K is not a real reading");
    assert_eq!(cpu_temp(None, None), (None, Source::Missing));
}

#[test]
fn gpu_temperature_prefers_the_driver_then_firmware() {
    assert_eq!(gpu_temp(Some(48.0), Some(50)), (Some(48.0), Source::GpuDriver));
    assert_eq!(gpu_temp(None, Some(50)), (Some(50.0), Source::Firmware));
    assert_eq!(gpu_temp(Some(0.0), Some(0)), (None, Source::Missing), "a sleeping GPU reports 0");
}

#[test]
fn without_the_firmware_interface_ember_monitors_instead_of_pretending() {
    use ember_hw::backend::detect_from;
    let mut hw = ember_hw::Hardware::new(detect_from(None, false));
    assert_eq!(hw.info().backend, "monitor");
    assert!(!hw.can_write());
    let s = hw.sensors();
    assert_eq!((s.cpu_fan_rpm, s.sources.fans), (None, Source::Missing));
    assert!(s.ram_total_gb > 0.0, "system readings still work");
    assert!(hw.set_mode(ember_hw::PerfMode::Turbo).is_err());
}

#[test]
fn demo_mode_readings_say_they_are_simulated() {
    let mut hw = ember_hw::open(true);
    let s = hw.sensors();
    assert_eq!(s.sources.cpu_temp, Source::Simulated);
    assert_eq!(s.sources.fans, Source::Simulated);
}
