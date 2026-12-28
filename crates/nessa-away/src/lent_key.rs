use serde_json::Value;
use std::{collections::HashSet, fmt, ops::Range};
use zeroize::Zeroizing;

const HIDDEN: u8 = b'*';
const TELLING: usize = 16;

#[derive(Clone, PartialEq, Eq)]
pub struct LentKey(Zeroizing<String>);

impl fmt::Debug for LentKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LentKey(..)")
    }
}

impl LentKey {
    pub fn new(key: Zeroizing<String>) -> Option<Self> {
        let printed = key.bytes().all(|byte| byte.is_ascii_graphic());
        (printed && key.len() > TELLING).then_some(Self(key))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn hide_in(&self, value: &mut Value) {
        hide_all(value, &self.pieces());
    }

    pub fn hide(&self, bytes: &mut [u8]) {
        hide(bytes, &self.pieces());
    }

    pub fn hidden(&self, text: String) -> String {
        let mut bytes = text.into_bytes();
        self.hide(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn pieces(&self) -> HashSet<&[u8]> {
        self.0.as_bytes().windows(TELLING).collect()
    }
}

fn hide_all(value: &mut Value, pieces: &HashSet<&[u8]>) {
    match value {
        Value::String(text) => {
            let mut bytes = std::mem::take(text).into_bytes();
            hide(&mut bytes, pieces);
            *text = String::from_utf8_lossy(&bytes).into_owned();
        }
        Value::Array(values) => {
            for value in values {
                hide_all(value, pieces);
            }
        }
        Value::Object(fields) => {
            for value in fields.values_mut() {
                hide_all(value, pieces);
            }
        }
        _ => {}
    }
}

fn hide(bytes: &mut [u8], pieces: &HashSet<&[u8]>) {
    let mut told: Vec<Range<usize>> = Vec::new();
    for (at, piece) in bytes.windows(TELLING).enumerate() {
        if pieces.contains(piece) {
            let end = at + TELLING;
            match told.last_mut() {
                Some(last) if at <= last.end => last.end = end,
                _ => told.push(at..end),
            }
        }
    }
    for part in told {
        bytes[part].fill(HIDDEN);
    }
}
