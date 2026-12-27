use std::fmt;

const TEXT_BYTES: usize = 36;
const HYPHENS: [usize; 4] = [8, 13, 18, 23];
const RESERVED_RUN: &[u8] = b"-ffff-ffff-ffff";

/// Stable client-selected UUID. Retrying creation retains this identity.
///
/// The run `-ffff-ffff-ffff-` inside a canonical UUID is not an identity.
/// An observe cursor is the last conversation's id, and the shared-page
/// continuation uses that run, so a conversation that carried it would make
/// the next observe skip the local catalogue.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ConversationId([u8; TEXT_BYTES]);

impl ConversationId {
    /// Reject malformed IDs before they can address local storage.
    pub fn new(value: &str) -> Result<Self, &'static str> {
        let text: [u8; TEXT_BYTES] = value
            .as_bytes()
            .try_into()
            .map_err(|_| "invalid conversation UUID")?;
        for (index, byte) in text.iter().enumerate() {
            match byte {
                b'-' if HYPHENS.contains(&index) => {}
                b'0'..=b'9' | b'a'..=b'f' if !HYPHENS.contains(&index) => {}
                b'A'..=b'F' if !HYPHENS.contains(&index) => {
                    return Err("conversation UUID is not canonical lowercase text");
                }
                _ => return Err("invalid conversation UUID"),
            }
        }
        if &text[HYPHENS[0]..HYPHENS[3]] == RESERVED_RUN {
            return Err("conversation UUID is reserved");
        }
        Ok(Self(text))
    }

    /// The address that opens this conversation in a Nessa window. It names a
    /// place only: it gives nobody access and carries no action.
    pub fn address(&self) -> String {
        format!("nessa://session/{self}")
    }

    /// The address of one message in this conversation: what `turn` was asked,
    /// or with `reply` what it answered. Any turn id is written so that the
    /// address holds inside a Markdown link.
    pub fn turn_address(&self, turn: &str, reply: bool) -> String {
        let mut address = self.address();
        address.push_str("/turn/");
        for byte in turn.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    address.push(char::from(byte));
                }
                _ => address.push_str(&format!("%{byte:02X}")),
            }
        }
        if reply {
            address.push_str("/reply");
        }
        address
    }
}

impl fmt::Debug for ConversationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ConversationId({self})")
    }
}

impl fmt::Display for ConversationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.pad(std::str::from_utf8(&self.0).map_err(|_| fmt::Error)?)
    }
}

#[cfg(test)]
mod tests {
    use super::ConversationId;

    const CANONICAL: &str = "0123abcd-ef45-4678-89ab-cdef01234567";

    #[test]
    fn a_canonical_uuid_is_a_conversation_and_the_shared_cursor_run_is_not() {
        for id in [
            CANONICAL,
            "00000000-0000-4000-8000-000000000001",
            "ffffffff-0000-4000-8000-000000000000",
        ] {
            let read = ConversationId::new(id).unwrap();
            assert_eq!(read.to_string(), id);
            assert_eq!(format!("{read:?}"), format!("ConversationId({id})"));
        }
        assert_eq!(
            ConversationId::new("00000001-ffff-ffff-ffff-000000000000"),
            Err("conversation UUID is reserved")
        );
        assert!(ConversationId::new("00000001-FFFF-FFFF-FFFF-000000000000").is_err());
    }

    #[test]
    fn only_lowercase_hex_and_hyphens_in_their_places_are_an_id() {
        for index in 0..CANONICAL.len() {
            for byte in 0..=127_u8 {
                let mut text = CANONICAL.as_bytes().to_vec();
                text[index] = byte;
                let text = String::from_utf8(text).unwrap();
                let fits = if [8, 13, 18, 23].contains(&index) {
                    byte == b'-'
                } else {
                    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
                };
                assert_eq!(ConversationId::new(&text).is_ok(), fits, "{text:?}");
            }
        }
    }

    #[test]
    fn other_spellings_of_a_uuid_are_refused() {
        let simple = CANONICAL.replace('-', "");
        for text in [
            String::new(),
            simple.clone(),
            format!("{{{CANONICAL}}}"),
            format!("urn:uuid:{CANONICAL}"),
            format!("{CANONICAL} "),
            CANONICAL[..35].to_string(),
            format!("{}é", &CANONICAL[..34]),
        ] {
            assert!(ConversationId::new(&text).is_err(), "{text:?}");
        }
    }
}
