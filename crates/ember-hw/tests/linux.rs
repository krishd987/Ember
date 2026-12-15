//! The Linux backend against a fake /sys tree (runs on every OS).
use ember_hw::backend::linux::{self, LinuxBackend};
use ember_hw::backend::Backend;
use ember_hw::curve::FanCurve;
use ember_hw::readings::Source;
use ember_hw::{Fan, PerfMode};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static N: AtomicU32 = AtomicU32::new(0);

fn root() -> PathBuf {
    let p = std::env::temp_dir().join(format!("ember-sys-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn put(root: &Path, rel: &str, v: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, format!("{v}\n")).unwrap();
}

fn get(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap().trim().to_string()
}

const CURVE: &str = "sys/class/hwmon/hwmon7";

/// A G732 as the asus-nb-wmi driver shows it.
fn laptop() -> PathBuf {
    let r = root();
    put(&r, "sys/class/dmi/id/product_name", "ROG Strix G732LXS_G732LXS");
    put(&r, "sys/devices/platform/asus-nb-wmi/throttle_thermal_policy", "1");
    put(&r, "sys/class/hwmon/hwmon5/name", "asus");
    put(&r, "sys/class/hwmon/hwmon5/fan1_input", "3400");
    put(&r, "sys/class/hwmon/hwmon5/fan2_input", "0");
    put(&r, "sys/class/hwmon/hwmon3/name", "coretemp");
    put(&r, "sys/class/hwmon/hwmon3/temp1_label", "Package id 0");
    put(&r, "sys/class/hwmon/hwmon3/temp1_input", "71000");
    put(&r, "sys/class/hwmon/hwmon3/temp2_label", "Core 0");
    put(&r, "sys/class/hwmon/hwmon3/temp2_input", "65000");
    put(&r, &format!("{CURVE}/name"), "asus_custom_fan_curve");
    let t = [30, 40, 50, 60, 70, 80, 90, 100];
    let pwm = [0, 25, 51, 89, 140, 165, 204, 255]; // 0,10,20,35,55,65,80,100 %
    for fan in 1..=2 {
        put(&r, &format!("{CURVE}/pwm{fan}_enable"), "2");
        for i in 0..8 {
            put(&r, &format!("{CURVE}/pwm{fan}_auto_point{}_temp", i + 1), &t[i].to_string());
            put(&r, &format!("{CURVE}/pwm{fan}_auto_point{}_pwm", i + 1), &pwm[i].to_string());
        }
    }
    r
}

#[test]
fn no_driver_means_no_backend() {
    let r = root();
    put(&r, "sys/class/dmi/id/product_name", "Some Desktop");
    assert!(LinuxBackend::open_at(&r).is_none());
}

#[test]
fn reads_product_mode_fans_and_cpu_temp() {
    let r = laptop();
    let mut b = LinuxBackend::open_at(&r).unwrap();
    assert_eq!(b.kind(), "hardware");
    assert_eq!(b.product(), "ROG Strix G732LXS_G732LXS");
    assert_eq!(b.stored_mode(), Some(PerfMode::Turbo));
    let s = b.sensors();
    assert_eq!(s.cpu_fan_rpm, Some(3400));
    assert_eq!(s.gpu_fan_rpm, Some(0), "a stopped fan is a real reading");
    assert_eq!(s.sources.fans, Source::Kernel);
    assert_eq!(s.cpu_temp_c, Some(71.0), "package sensor, not a single core");
    assert_eq!(s.sources.cpu_temp, Source::Kernel);
}

#[test]
fn cpu_temp_falls_back_to_thermal_zones() {
    let r = root();
    put(&r, "sys/class/thermal/thermal_zone0/type", "acpitz");
    put(&r, "sys/class/thermal/thermal_zone0/temp", "45000");
    put(&r, "sys/class/thermal/thermal_zone1/type", "x86_pkg_temp");
    put(&r, "sys/class/thermal/thermal_zone1/temp", "62500");
    assert_eq!(linux::cpu_temp_at(&r), Some(62.5));
    put(&r, "sys/class/thermal/thermal_zone1/type", "iwlwifi_1");
    assert_eq!(linux::cpu_temp_at(&r), Some(62.5), "hottest zone when no package zone");
    assert_eq!(linux::cpu_temp_at(&root()), None);
}

#[test]
fn amd_cpus_use_tctl() {
    let r = root();
    put(&r, "sys/class/hwmon/hwmon2/name", "k10temp");
    put(&r, "sys/class/hwmon/hwmon2/temp1_label", "Tctl");
    put(&r, "sys/class/hwmon/hwmon2/temp1_input", "80250");
    assert_eq!(linux::cpu_temp_at(&r), Some(80.3));
}

#[test]
fn set_mode_writes_the_firmware_value() {
    let r = laptop();
    let mut b = LinuxBackend::open_at(&r).unwrap();
    b.set_mode(PerfMode::Silent).unwrap();
    assert_eq!(get(&r, "sys/devices/platform/asus-nb-wmi/throttle_thermal_policy"), "2");
    assert_eq!(b.stored_mode(), Some(PerfMode::Silent));
}

#[test]
fn platform_profile_when_policy_file_is_missing() {
    let r = laptop();
    fs::remove_file(r.join("sys/devices/platform/asus-nb-wmi/throttle_thermal_policy")).unwrap();
    put(&r, "sys/firmware/acpi/platform_profile", "balanced");
    let mut b = LinuxBackend::open_at(&r).unwrap();
    assert_eq!(b.stored_mode(), Some(PerfMode::Balanced));
    b.set_mode(PerfMode::Turbo).unwrap();
    assert_eq!(get(&r, "sys/firmware/acpi/platform_profile"), "performance");
    b.set_mode(PerfMode::Silent).unwrap();
    assert_eq!(get(&r, "sys/firmware/acpi/platform_profile"), "quiet");
}

#[test]
fn reads_the_active_modes_curve_in_percent() {
    let r = laptop();
    let b = LinuxBackend::open_at(&r).unwrap();
    assert_eq!(b.read_curve(PerfMode::Turbo, Fan::Cpu).unwrap(), FanCurve::reference());
    assert!(b.read_curve(PerfMode::Silent, Fan::Cpu).is_err(), "the kernel only shows the active mode's curve");
}

#[test]
fn writes_a_curve_and_switches_it_on() {
    let r = laptop();
    let mut b = LinuxBackend::open_at(&r).unwrap();
    let mut c = FanCurve::reference();
    c.points[7].duty = 90;
    b.write_curve(Fan::Gpu, &c).unwrap();
    assert_eq!(get(&r, &format!("{CURVE}/pwm2_auto_point8_pwm")), "230");
    assert_eq!(get(&r, &format!("{CURVE}/pwm2_auto_point1_temp")), "30");
    assert_eq!(get(&r, &format!("{CURVE}/pwm2_enable")), "1");
    assert_eq!(get(&r, &format!("{CURVE}/pwm1_enable")), "2", "the other fan is untouched");
}

#[test]
fn no_curve_device_means_unsupported() {
    let r = laptop();
    fs::remove_dir_all(r.join(CURVE)).unwrap();
    let mut b = LinuxBackend::open_at(&r).unwrap();
    assert!(b.read_curve(PerfMode::Turbo, Fan::Cpu).is_err());
    assert!(b.write_curve(Fan::Cpu, &FanCurve::reference()).is_err());
}

#[test]
fn product_name_without_dmi() {
    assert_eq!(linux::product_at(&root()), "Unknown laptop");
}

#[test]
fn hardware_learns_each_modes_factory_curve_after_switching() {
    let r = laptop();
    put(&r, &format!("{CURVE}/pwm1_auto_point8_pwm"), "230"); // 90 %
    let mut hw = ember_hw::Hardware::new(Box::new(LinuxBackend::open_at(&r).unwrap()));
    assert_eq!(hw.mode(), PerfMode::Turbo, "starts in the mode the laptop is in");
    assert_eq!(hw.factory_curve(PerfMode::Turbo, Fan::Cpu).points[7].duty, 90);
    assert_eq!(hw.factory_curve(PerfMode::Silent, Fan::Cpu), FanCurve::reference(), "unknown until visited");
    hw.set_mode(PerfMode::Silent).unwrap();
    assert_eq!(hw.factory_curve(PerfMode::Silent, Fan::Cpu).points[7].duty, 90);
}
