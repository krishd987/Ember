//! Per-key lighting through the public Hardware API, using a fake backend
//! that records what would reach the lighting controller.
use ember_hw::aura::{AuraState, Color, PowerZones};
use ember_hw::backend::Backend;
use ember_hw::curve::FanCurve;
use ember_hw::keyboard::LED_COUNT;
use ember_hw::{Fan, Hardware, HwError, LightingDevice, PerfMode, Sensors};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

struct Fake {
    product: &'static str,
    sent: Arc<Mutex<Vec<[Color; LED_COUNT]>>>,
}

impl Backend for Fake {
    fn kind(&self) -> &'static str { "hardware" }
    fn product(&self) -> String { self.product.into() }
    fn gpu_name(&self) -> Option<String> { None }
    fn sensors(&mut self) -> Sensors { Sensors::default() }
    fn set_mode(&mut self, _: PerfMode) -> Result<(), HwError> { Ok(()) }
    fn read_curve(&self, _: PerfMode, _: Fan) -> Result<FanCurve, HwError> { Ok(FanCurve::reference()) }
    fn write_curve(&mut self, _: Fan, _: &FanCurve) -> Result<(), HwError> { Ok(()) }
    fn set_aura(&mut self, _: &AuraState) -> Result<(), HwError> { Ok(()) }
    fn set_power_zones(&mut self, _: &PowerZones) -> Result<(), HwError> { Ok(()) }
    fn lighting_devices(&self) -> Vec<LightingDevice> { vec![] }
    fn set_per_key(&mut self, frame: &[Color; LED_COUNT]) -> Result<(), HwError> {
        self.sent.lock().unwrap().push(*frame);
        Ok(())
    }
}

fn hw(product: &'static str) -> (Hardware, Arc<Mutex<Vec<[Color; LED_COUNT]>>>) {
    let sent = Arc::new(Mutex::new(vec![]));
    (Hardware::new(Box::new(Fake { product, sent: sent.clone() })), sent)
}

const RED: Color = Color { r: 255, g: 0, b: 0 };
const BASE: Color = Color { r: 1, g: 2, b: 3 };

#[test]
fn verified_laptop_receives_the_painted_frame() {
    let (mut hw, sent) = hw("ROG Strix G732LXS_G732LXS");
    assert!(hw.keyboard_layout().is_some());
    let keys = BTreeMap::from([("esc".to_string(), RED)]);
    hw.set_per_key(BASE, &keys).unwrap();
    let frames = sent.lock().unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0][21], RED);
    assert_eq!(frames[0][23], BASE);
}

#[test]
fn per_key_is_refused_without_a_known_layout_or_verification() {
    let (mut hw, sent) = hw("ROG Zephyrus G14 GA401QM_GA401QM");
    assert!(hw.keyboard_layout().is_none());
    assert!(hw.set_per_key(BASE, &BTreeMap::new()).is_err());
    assert!(sent.lock().unwrap().is_empty());
}

#[test]
fn the_simulated_laptop_has_a_keyboard_to_paint() {
    let mut hw = ember_hw::open(true);
    assert!(hw.keyboard_layout().is_some());
    hw.set_per_key(BASE, &BTreeMap::new()).unwrap();
}
