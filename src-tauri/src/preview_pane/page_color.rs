pub(super) fn is_page_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg_attr(windows, allow(dead_code))]
const ALIKE: u8 = 8;

#[cfg_attr(windows, allow(dead_code))]
pub(super) fn painted_color(pixels: &[[u8; 3]]) -> Option<String> {
    let alike = |pixel: [u8; 3]| {
        pixels
            .iter()
            .copied()
            .filter(move |each| (0..3).all(|part| each[part].abs_diff(pixel[part]) <= ALIKE))
    };
    let most = pixels
        .iter()
        .copied()
        .max_by_key(|pixel| alike(*pixel).count())?;
    let shared: Vec<_> = alike(most).collect();
    let shown = if shared.len() * 3 >= pixels.len() {
        &shared
    } else {
        pixels
    };
    let mean = |part: usize| {
        let sum: usize = shown.iter().map(|pixel| usize::from(pixel[part])).sum();
        (sum + shown.len() / 2) / shown.len()
    };
    Some(format!("#{:02x}{:02x}{:02x}", mean(0), mean(1), mean(2)))
}

#[cfg(test)]
mod tests {
    use super::{is_page_color, painted_color};

    #[test]
    fn a_picture_answers_its_main_colour_or_its_mean() {
        let red = [224, 83, 55];
        assert_eq!(painted_color(&[]), None);
        assert_eq!(painted_color(&[red; 64]).as_deref(), Some("#e05337"));
        let candies = [vec![red; 40], vec![[250, 200, 90]; 24]].concat();
        assert_eq!(painted_color(&candies).as_deref(), Some("#e05337"));
        let photo: Vec<[u8; 3]> = (0..=10).map(|step| [step * 20, step * 20, 0]).collect();
        assert_eq!(painted_color(&photo).as_deref(), Some("#646400"));
    }

    #[test]
    fn only_a_six_digit_hex_colour_leaves_the_page() {
        for good in ["#000000", "#0d1117", "#FFFFFF"] {
            assert!(is_page_color(good), "{good}");
        }
        for bad in [
            "",
            "#fff",
            "ffffff",
            "red",
            "#12345g",
            "#1234567",
            "url(https://a.test)",
            "#ééé",
        ] {
            assert!(!is_page_color(bad), "{bad}");
        }
    }
}
