use ember_hw::aura::*;
use ember_hw::backend::simulated::Simulated;
use ember_hw::curve::*;
use ember_hw::models::*;
use ember_hw::*;

fn curve(t: [u8; 8], d: [u8; 8]) -> FanCurve {
    let mut b = [0u8; 16]; b[..8].copy_from_slice(&t); b[8..].copy_from_slice(&d);
    FanCurve::from_bytes(&b).unwrap()
}

#[test] fn curve_bytes_round_trip() {
    let c = FanCurve::reference();
    assert_eq!(FanCurve::from_bytes(&c.to_bytes()).unwrap(), c);
    assert_eq!(c.to_bytes()[0], 30); assert_eq!(c.to_bytes()[8], 0);
}
#[test] fn empty_curve_is_malformed() {
    assert_eq!(FanCurve::from_bytes(&[0u8; 16]), Err(CurveError::Malformed));
    assert_eq!(FanCurve::from_bytes(&[1u8; 8]), Err(CurveError::Malformed));
}
#[test] fn validation_names_the_point() {
    let c = curve([30, 40, 40, 60, 70, 80, 90, 100], [0, 10, 20, 30, 40, 50, 60, 70]);
    assert_eq!(c.validate(), Err(CurveError::TempNotRising { point: 3 }));
    let c = curve([30, 40, 50, 60, 70, 80, 90, 100], [0, 10, 20, 15, 40, 50, 60, 70]);
    assert_eq!(c.validate(), Err(CurveError::DutyFalling { point: 4 }));
    let c = curve([30, 40, 50, 60, 70, 80, 90, 100], [0, 10, 20, 30, 40, 50, 60, 120]);
    assert_eq!(c.validate(), Err(CurveError::DutyOutOfRange { point: 8, duty: 120 }));
}
#[test] fn safety_floor_raises_only_hot_points() {
    let factory = FanCurve::reference(); // 80→65, 90→80, 100→100
    let quiet = curve([30, 40, 50, 60, 70, 80, 90, 100], [0, 0, 0, 0, 10, 20, 30, 40]);
    let (safe, raised) = quiet.with_safety_floor(&factory);
    assert!(raised);
    assert_eq!(safe.points[5].duty, 20, "80 °C is below the floor threshold");
    assert_eq!(safe.points[6].duty, 80);
    assert_eq!(safe.points[7].duty, 100);
    assert!(safe.validate().is_ok());
    let (same, raised) = factory.with_safety_floor(&factory);
    assert!(!raised); assert_eq!(same, factory);
}
#[test] fn interpolation() {
    let f = FanCurve::reference();
    assert_eq!(f.duty_at(10.0), 0.0); assert_eq!(f.duty_at(85.0), 72.5); assert_eq!(f.duty_at(200.0), 100.0);
}
#[test] fn effect_message_layout() {
    let s = AuraState { effect: Effect::Breathe, color: Color { r: 1, g: 2, b: 3 }, color2: Color { r: 4, g: 5, b: 6 }, speed: Speed::Fast, brightness: 3 };
    let m = effect_message(&s);
    assert_eq!(&m[..13], &[0x5d, 0xb3, 0, 1, 1, 2, 3, 0xf5, 0, 1, 4, 5, 6]);
    let black = AuraState { color: Color::BLACK, ..AuraState::default() };
    assert_eq!(effect_message(&black)[9], 0xff);
    assert_eq!(Effect::Strobe.code(), 10);
}
#[test] fn power_message_bits() {
    let all_off = PowerZones { keyboard: off(), logo: off(), lightbar: off(), lid: off(), rear: off() };
    assert_eq!(power_message(&all_off), [0x5d, 0xbd, 1, 0, 0, 0, 0, 0xff]);
    let mut z = all_off; z.keyboard.awake = true; z.logo.boot = true; z.lightbar.awake = true;
    let m = power_message(&z);
    assert_eq!(m[3], 0b0000_1001); assert_eq!(m[4], 0b0000_0101);
    assert_eq!(brightness_message(9), [0x5a, 0xba, 0xc5, 0xc4, 3]);
}
fn off() -> ZonePower { ZonePower { boot: false, awake: false, sleep: false, shutdown: false } }
#[test] fn model_gate() {
    assert_eq!(model_code("ROG Strix G732LXS_G732LXS"), "G732LXS");
    assert!(lookup("ROG Strix G732LXS_G732LXS").is_some());
    assert!(lookup("ROG Zephyrus G14 GA401QM_GA401QM").is_none());
    assert!(lookup("").is_none());
}
#[test] fn perf_mode_values() {
    assert_eq!([PerfMode::Balanced.acpi_value(), PerfMode::Turbo.acpi_value(), PerfMode::Silent.acpi_value()], [0, 1, 2]);
    assert_eq!([PerfMode::Balanced.curve_slot(), PerfMode::Turbo.curve_slot(), PerfMode::Silent.curve_slot()], [0, 2, 1]);
}
#[test] fn simulated_hardware_end_to_end() {
    let mut hw = Hardware::new(Box::new(Simulated::new()));
    assert!(hw.can_write());
    hw.set_mode(PerfMode::Turbo).unwrap();
    let s = hw.sensors();
    assert!(s.cpu_temp_c.is_some() && s.cpu_fan_rpm.is_some() && s.ram_total_gb > 0.0);
    let quiet = curve([30, 40, 50, 60, 70, 80, 90, 100], [0, 0, 0, 0, 0, 0, 0, 0]);
    let w = hw.set_curve(Fan::Cpu, &quiet).unwrap();
    assert!(w.raised_for_safety);
    assert!(hw.set_curve(Fan::Cpu, &curve([30, 30, 50, 60, 70, 80, 90, 100], [0; 8])).is_err());
    hw.set_aura(&AuraState::default()).unwrap();
}
#[test] fn watchdog_needs_custom_curve_and_sustained_heat() {
    let mut hw = Hardware::new(Box::new(Simulated::new()));
    let hot = Sensors { cpu_temp_c: Some(97.0), ..Sensors::default() };
    assert!(!hw.watchdog_tick(&hot), "factory curves: nothing to restore");
    hw.set_curve(Fan::Cpu, &FanCurve::reference()).unwrap();
    assert!(!hw.watchdog_tick(&hot), "acts only after the hold time");
}
