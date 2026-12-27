use super::straightened;

fn premultiplied(channel: u8, alpha: u8) -> u8 {
    ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8
}

#[test]
fn a_pixel_that_was_never_multiplied_is_handed_back_as_it_is() {
    for pixel in [
        [0, 0, 0, 255],
        [12, 34, 56, 255],
        [255, 255, 255, 255],
        [0, 0, 0, 0],
        [200, 100, 50, 0],
    ] {
        assert_eq!(straightened(pixel), pixel, "{pixel:?}");
    }
}

#[test]
fn a_see_through_pixel_is_divided_by_its_own_alpha() {
    assert_eq!(straightened([64, 32, 16, 128]), [128, 64, 32, 128]);
    assert_eq!(straightened([1, 0, 1, 1]), [255, 0, 255, 1]);
    assert_eq!(straightened([254, 127, 0, 254]), [255, 128, 0, 254]);
}

#[test]
fn every_channel_survives_the_round_trip_within_a_step() {
    for alpha in 1..u8::MAX {
        for channel in 0..=u8::MAX {
            let stored = premultiplied(channel, alpha);
            let [recovered, ..] = straightened([stored, 0, 0, alpha]);
            let step = (255_u32.div_ceil(u32::from(alpha))) as i32;
            let drift = i32::from(recovered) - i32::from(channel);
            assert!(
                drift.abs() <= step,
                "alpha {alpha}, channel {channel}: {stored} became {recovered}"
            );
        }
    }
}

#[test]
fn a_channel_brighter_than_its_alpha_is_held_at_full_rather_than_wrapping() {
    for alpha in [1, 127, 254] {
        assert_eq!(straightened([255, 255, 255, alpha]), [255, 255, 255, alpha]);
    }
    assert_eq!(straightened([2, 2, 2, 1]), [255, 255, 255, 1]);
    assert_eq!(straightened([128, 130, 200, 128]), [255, 255, 255, 128]);
}

#[test]
fn a_whole_buffer_is_straightened_pixel_by_pixel() {
    let mut buffer = vec![64, 32, 16, 128, 7, 8, 9, 255, 0, 0, 0, 0];
    super::straighten_alpha(&mut buffer);
    assert_eq!(buffer, vec![128, 64, 32, 128, 7, 8, 9, 255, 0, 0, 0, 0]);
}
