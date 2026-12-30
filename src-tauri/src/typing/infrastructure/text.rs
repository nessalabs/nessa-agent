use std::ops::Range;

fn byte_at(text: &str, unit: usize) -> Option<usize> {
    let mut units = 0;
    for (at, each) in text.char_indices() {
        if units == unit {
            return Some(at);
        }
        units += each.len_utf16();
        if units > unit {
            return None;
        }
    }
    (units == unit).then_some(text.len())
}

pub(super) fn from_units(text: &str, units: Range<usize>) -> Option<Range<usize>> {
    Some(byte_at(text, units.start)?..byte_at(text, units.end)?)
}

pub(super) fn to_units(text: &str, bytes: Range<usize>) -> Range<usize> {
    let units = |text: &str| text.encode_utf16().count();
    let start = units(&text[..bytes.start]);
    start..start + units(&text[bytes])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_survive_letters_that_take_two_units() {
        let text = "a👋é b";
        for (at, _) in text.char_indices() {
            for (end, _) in text[at..].char_indices() {
                let bytes = at..at + end;
                assert_eq!(from_units(text, to_units(text, bytes.clone())), Some(bytes));
            }
        }
        assert_eq!(from_units(text, 0..2), None);
        assert_eq!(from_units(text, 0..9), None);
        assert_eq!(from_units("", 0..0), Some(0..0));
    }
}
