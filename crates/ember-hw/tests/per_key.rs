//! Per-key colour frames turned into lighting-controller packets. Byte
//! positions come from the protocol references (asusctl's packet table).
use ember_hw::aura::{per_key_packets, Color};
use ember_hw::keyboard::LED_COUNT;

const RED: Color = Color { r: 0xff, g: 0, b: 0 };
const BLUE: Color = Color { r: 0, g: 0, b: 0xff };

fn frame() -> [Color; LED_COUNT] {
    [Color::BLACK; LED_COUNT]
}

#[test]
fn a_frame_is_an_init_eleven_key_packets_and_an_extras_packet() {
    let p = per_key_packets(&frame());
    assert_eq!(p.len(), 13);
    assert!(p.iter().all(|x| x.len() == 64));
    assert_eq!(&p[0][..3], &[0x5d, 0xbc, 0x00]);
    assert!(p[0][3..].iter().all(|b| *b == 0));
}

#[test]
fn key_packets_carry_sixteen_leds_each_and_seven_in_the_last() {
    let p = per_key_packets(&frame());
    assert_eq!(&p[1][..9], &[0x5d, 0xbc, 0x00, 0x01, 0x01, 0x01, 0, 16, 0x00]);
    assert_eq!(&p[2][..9], &[0x5d, 0xbc, 0x00, 0x01, 0x01, 0x01, 16, 16, 0x00]);
    assert_eq!(&p[11][..9], &[0x5d, 0xbc, 0x00, 0x01, 0x01, 0x01, 160, 7, 0x00]);
}

#[test]
fn esc_colour_lands_where_the_controller_reads_it() {
    let mut f = frame();
    f[21] = RED; // Esc
    let p = per_key_packets(&f);
    assert_eq!(&p[2][24..27], &[0xff, 0, 0]);
    assert_eq!(p.iter().map(|x| x.iter().filter(|b| **b == 0xff).count()).sum::<usize>(), 1);
}

#[test]
fn logo_and_lid_go_in_the_extras_packet() {
    let mut f = frame();
    f[167] = BLUE; // logo
    f[177] = RED; // right lid strip
    let p = per_key_packets(&f);
    assert_eq!(&p[12][..9], &[0x5d, 0xbc, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00]);
    assert_eq!(&p[12][9..12], &[0, 0, 0xff]);
    assert_eq!(&p[12][39..42], &[0xff, 0, 0]);
}
