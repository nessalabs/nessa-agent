const LEAST_DIGITS_FOR_AN_ENDING: usize = 7;

pub fn same_address(one: &str, other: &str) -> bool {
    if !one.trim().is_empty() && one.trim().eq_ignore_ascii_case(other.trim()) {
        return true;
    }
    if one.contains('@') || other.contains('@') {
        return false;
    }
    let (one, other) = (Number::read(one), Number::read(other));
    if one.digits.is_empty() || other.digits.is_empty() {
        return false;
    }
    if one.whole && other.whole {
        return one.digits == other.digits;
    }
    let (short, long) = if one.digits.len() <= other.digits.len() {
        (one, other)
    } else {
        (other, one)
    };
    let ending = short.digits.strip_prefix('0').unwrap_or(&short.digits);
    short.digits == long.digits
        || (!short.whole
            && ending.len() >= LEAST_DIGITS_FOR_AN_ENDING
            && long.digits.ends_with(ending))
}

pub fn exactly_the_same(one: &str, other: &str) -> bool {
    let whole = |text: &str| text.contains('@') || Number::read(text).whole;
    whole(one) && whole(other) && same_address(one, other)
}

struct Number {
    digits: String,
    whole: bool,
}

impl Number {
    fn read(text: &str) -> Self {
        let letters = text.chars().any(char::is_alphabetic);
        let digits = text.chars().filter(char::is_ascii_digit);
        Self {
            digits: if letters {
                String::new()
            } else {
                digits.collect()
            },
            whole: text.trim_start().starts_with('+'),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_messages_003_one_number_written_two_ways_is_one_address() {
        for (one, other) in [
            ("(604) 555-0142", "+16045550142"),
            ("604.555.0101", "+1 604 555 0101"),
            ("+91 98200 55501", "+919820055501"),
            ("020 7946 0958", "+442079460958"),
            ("Mia.Chen@Example.com", "mia.chen@example.com"),
            ("72975", "72975"),
            ("VM-HDFCBK", "vm-hdfcbk"),
        ] {
            assert!(same_address(one, other), "{one} and {other}");
            assert!(same_address(other, one), "{other} and {one}");
        }
    }

    #[test]
    fn spec_messages_019_a_number_that_only_ends_the_same_is_not_exactly_it() {
        assert!(exactly_the_same("+1 (604) 555-0142", "+16045550142"));
        assert!(exactly_the_same("Mia@Example.com", "mia@example.com"));
        assert!(!exactly_the_same("555-0142", "+16045550142"));
        assert!(!exactly_the_same("+16045550142", "6045550142"));
    }

    #[test]
    fn spec_messages_003_different_addresses_stay_apart() {
        for (one, other) in [
            ("+16045550142", "+446045550142"),
            ("+16045550142", "+16045550143"),
            ("0142", "+16045550142"),
            ("mia@example.com", "mia.chen@example.com"),
            ("Satish", "+16045550142"),
            ("", ""),
        ] {
            assert!(!same_address(one, other), "{one} and {other}");
            assert!(!same_address(other, one), "{other} and {one}");
        }
    }
}
