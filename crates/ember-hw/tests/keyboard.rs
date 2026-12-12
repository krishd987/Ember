//! Per-key keyboard layout. Expected LED numbers come from the protocol
//! references (asusctl's packet table, cross-checked with g-helper), not from
//! Ember's own table.
use ember_hw::keyboard::{layout_for, Group};

fn g732() -> ember_hw::keyboard::KeyboardLayout {
    layout_for("ROG Strix G732LXS_G732LXS").expect("G732 has a per-key layout")
}

fn leds(id: &str) -> Vec<u8> {
    g732().keys.iter().find(|k| k.id == id).unwrap_or_else(|| panic!("no key {id}")).leds.clone()
}

#[test]
fn known_keys_light_the_documented_leds() {
    assert_eq!(leds("esc"), vec![21]);
    assert_eq!(leds("f1"), vec![23]);
    assert_eq!(leds("tab"), vec![63]);
    assert_eq!(leds("caps"), vec![84]);
    assert_eq!(leds("z"), vec![107]);
    assert_eq!(leds("space"), vec![130, 131, 132, 133, 134]);
    assert_eq!(leds("up"), vec![139]);
    assert_eq!(leds("left"), vec![159]);
    assert_eq!(leds("down"), vec![160]);
    assert_eq!(leds("right"), vec![161]);
}

#[test]
fn no_led_lights_two_keys_and_all_fit_in_one_frame() {
    let mut seen = std::collections::HashMap::new();
    for k in g732().keys {
        assert!(!k.leds.is_empty(), "{} has no LED", k.id);
        for led in k.leds {
            assert!((led as usize) < ember_hw::keyboard::LED_COUNT, "{} uses LED {led}", k.id);
            if let Some(other) = seen.insert(led, k.id) {
                panic!("LED {led} is used by both {other} and {}", k.id);
            }
        }
    }
}

#[test]
fn logo_lightbar_and_lid_use_the_documented_leds() {
    let l = g732();
    let of = |g: Group| l.keys.iter().filter(|k| k.group == g).flat_map(|k| k.leds.clone()).collect::<Vec<_>>();
    assert_eq!(of(Group::Logo), vec![167]);
    // Left to right along the front edge; the hardware numbers them right to left.
    assert_eq!(of(Group::Lightbar), vec![174, 173, 172, 171, 170, 169]);
    assert_eq!(of(Group::Lid), vec![176, 177]);
}

#[test]
fn unknown_models_have_no_per_key_layout() {
    assert!(layout_for("ROG Strix G513QM_G513QM").is_none());
    assert!(layout_for("").is_none());
}

#[test]
fn a_frame_paints_chosen_keys_and_gives_the_rest_the_base_colour() {
    use ember_hw::aura::Color;
    use ember_hw::keyboard::frame;
    let base = Color { r: 10, g: 20, b: 30 };
    let red = Color { r: 255, g: 0, b: 0 };
    let mut chosen = std::collections::BTreeMap::new();
    chosen.insert("esc".to_string(), red);
    chosen.insert("space".to_string(), red);
    chosen.insert("not_a_key".to_string(), red);
    let f = frame(&g732(), base, &chosen);
    assert_eq!(f[21], red); // Esc
    assert!((130..=134).all(|i| f[i] == red)); // every Space LED
    assert_eq!(f[23], base); // F1 keeps the base colour
    assert_eq!(f[167], base); // so does the logo
    assert_eq!(f[0], Color::BLACK); // no key uses LED 0
}

#[test]
fn rows_line_up_and_up_sits_above_down() {
    let l = g732();
    let key = |id: &str| l.keys.iter().find(|k| k.id == id).unwrap().clone();
    for id in ["del", "home", "pgup", "pgdn", "end", "rfn", "right"] {
        let k = key(id);
        assert!((k.x + k.w - l.width).abs() < 1e-4, "{id} should end at the right edge");
    }
    assert!((key("up").x - key("down").x).abs() < 1e-4);
}
