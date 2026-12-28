const ACROSS: usize = 20;
const DOWN: usize = 40;
const NEAR: u8 = 24;
const MOSTLY: usize = 90;

type Color = [u8; 3];

fn number(bytes: &[u8], at: usize) -> Option<i32> {
    let four = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(four))
}

fn samples(bmp: &[u8]) -> Option<Vec<Color>> {
    if !bmp.starts_with(b"BM") {
        return None;
    }
    let first = usize::try_from(number(bmp, 10)?).ok()?;
    let wide = usize::try_from(number(bmp, 18)?).ok()?;
    let high = number(bmp, 22)?.unsigned_abs() as usize;
    let bits = usize::from(u16::from_le_bytes(bmp.get(28..30)?.try_into().ok()?));
    if wide == 0 || high == 0 || !matches!(bits, 24 | 32) {
        return None;
    }
    let row = wide.checked_mul(bits)?.div_ceil(32) * 4;
    let spots = (0..DOWN).flat_map(|down| (0..ACROSS).map(move |across| (across, down)));
    spots
        .map(|(across, down)| {
            let y = (2 * down + 1) * high / (2 * DOWN);
            let x = (2 * across + 1) * wide / (2 * ACROSS);
            let at = first + y.checked_mul(row)? + x * bits / 8;
            bmp.get(at..at + 3)?.try_into().ok()
        })
        .collect()
}

fn near(one: &Color, other: &Color) -> bool {
    one.iter()
        .zip(other)
        .all(|(one, other)| one.abs_diff(*other) <= NEAR)
}

pub(crate) fn is_start_screen(bmp: &[u8]) -> Option<bool> {
    let samples = samples(bmp)?;
    let alike = |color: &Color| samples.iter().filter(|other| near(color, other)).count();
    let most = samples.iter().map(alike).max()?;
    Some(most * 100 >= samples.len() * MOSTLY)
}

#[cfg(test)]
mod tests {
    use super::is_start_screen;

    fn picture(bits: u16, high: i32, color: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let wide = 101_usize;
        let row = (wide * usize::from(bits)).div_ceil(32) * 4;
        let rows = high.unsigned_abs() as usize;
        let mut bmp = vec![0; 54 + row * rows];
        bmp[..2].copy_from_slice(b"BM");
        bmp[10..14].copy_from_slice(&54_i32.to_le_bytes());
        bmp[18..22].copy_from_slice(&(wide as i32).to_le_bytes());
        bmp[22..26].copy_from_slice(&high.to_le_bytes());
        bmp[28..30].copy_from_slice(&bits.to_le_bytes());
        for y in 0..rows {
            for x in 0..wide {
                let at = 54 + y * row + x * usize::from(bits) / 8;
                bmp[at..at + 3].fill(color(x, y));
            }
        }
        bmp
    }

    #[test]
    fn spec_sim_003_a_logo_on_one_color_is_the_start_screen_and_a_full_one_is_not() {
        for (bits, high) in [(32, -200), (24, 200)] {
            for ground in [0, 255] {
                let logo = |x: usize, y: usize| {
                    let is_logo = (40..60).contains(&x) && (90..115).contains(&y);
                    if is_logo {
                        255 - ground
                    } else {
                        ground
                    }
                };
                assert_eq!(is_start_screen(&picture(bits, high, logo)), Some(true));
            }
            let home = |x: usize, y: usize| ((x * 2 + y) % 256) as u8;
            assert_eq!(is_start_screen(&picture(bits, high, home)), Some(false));
        }
    }

    #[test]
    fn spec_sim_003_what_is_not_a_picture_says_nothing() {
        let whole = picture(32, 200, |_, _| 0);
        assert_eq!(is_start_screen(&whole[..whole.len() / 2]), None);
        assert_eq!(is_start_screen(b"BM"), None);
        assert_eq!(is_start_screen(b"no picture"), None);
    }
}
