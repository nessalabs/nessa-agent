const STRING_CLASS: &[u8] = b"NSString";
const STARTS_TEXT: u8 = b'+';
const TWO_BYTE_LENGTH: u8 = 0x81;
const FOUR_BYTE_LENGTH: u8 = 0x82;
const FILE_STANDS_HERE: char = '\u{fffc}';

pub(crate) fn words(text: Option<String>, attributed: Option<&[u8]>) -> String {
    let text = text
        .filter(|text| !text.is_empty())
        .or_else(|| attributed.and_then(text_in))
        .unwrap_or_default();
    text.replace(FILE_STANDS_HERE, "").trim().to_owned()
}

fn text_in(attributed: &[u8]) -> Option<String> {
    let class = find(attributed, STRING_CLASS)? + STRING_CLASS.len();
    let after = &attributed[class..];
    let start = after.iter().position(|byte| *byte == STARTS_TEXT)? + 1;
    let rest = &after[start..];
    let (length, rest) = match *rest.first()? {
        TWO_BYTE_LENGTH => {
            let length = u16::from_le_bytes(rest.get(1..3)?.try_into().ok()?);
            (usize::from(length), &rest[3..])
        }
        FOUR_BYTE_LENGTH => {
            let length = u32::from_le_bytes(rest.get(1..5)?.try_into().ok()?);
            (usize::try_from(length).ok()?, &rest[5..])
        }
        length => (usize::from(length), &rest[1..]),
    };
    Some(String::from_utf8_lossy(rest.get(..length)?).into_owned())
}

fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes.windows(wanted.len()).position(|part| part == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributed(length: &[u8], text: &str) -> Vec<u8> {
        let mut bytes =
            b"\x04\x0bstreamtyped\x81\xe8\x03\x84\x84\x08NSString\x01\x94\x84\x01+".to_vec();
        bytes.extend_from_slice(length);
        bytes.extend_from_slice(text.as_bytes());
        bytes.extend_from_slice(b"\x86\x84\x02iI");
        bytes
    }

    #[test]
    fn spec_messages_004_text_is_read_from_the_styled_copy() {
        let long = "é".repeat(200);
        let longest = "b".repeat(70_000);
        for (length, text) in [
            (vec![2], "ok"),
            (vec![0x81, 0x90, 0x01], long.as_str()),
            (vec![0x82, 0x70, 0x11, 0x01, 0x00], longest.as_str()),
        ] {
            assert_eq!(words(None, Some(&attributed(&length, text))), text);
        }
    }

    #[test]
    fn spec_messages_004_plain_text_wins_and_file_marks_go() {
        let styled = attributed(&[2], "no");
        assert_eq!(words(Some("yes".into()), Some(&styled)), "yes");
        assert_eq!(words(Some("\u{fffc}\u{fffc}Look!".into()), None), "Look!");
        assert_eq!(words(None, None), "");
    }

    #[test]
    fn spec_messages_004_a_broken_copy_reads_as_nothing() {
        let whole = attributed(&[0x81, 5, 0], "hello");
        let text_starts = find(&whole, b"hello").unwrap();
        for end in 0..text_starts + 5 {
            assert_eq!(words(None, Some(&whole[..end])), "", "cut at {end}");
        }
    }
}
