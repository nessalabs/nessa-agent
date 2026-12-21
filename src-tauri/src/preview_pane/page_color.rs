pub(super) fn is_page_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::is_page_color;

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
