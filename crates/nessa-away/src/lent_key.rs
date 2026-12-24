use serde_json::Value;
use std::fmt;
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
        match value {
            Value::String(text) => {
                let mut bytes = std::mem::take(text).into_bytes();
                self.hide(&mut bytes);
                *text = String::from_utf8_lossy(&bytes).into_owned();
            }
            Value::Array(values) => values.iter_mut().for_each(|value| self.hide_in(value)),
            Value::Object(fields) => fields.values_mut().for_each(|value| self.hide_in(value)),
            _ => {}
        }
    }

    pub fn hide(&self, bytes: &mut [u8]) {
        let key = self.0.as_bytes();
        let mut from = 0;
        while let Some(at) = bytes[from..]
            .windows(key.len())
            .position(|part| part == key)
        {
            let start = from + at;
            from = start + key.len();
            bytes[start..from].fill(HIDDEN);
        }
        let pieces = || (TELLING..key.len()).rev();
        if let Some(end) = pieces().find(|size| bytes.ends_with(&key[..*size])) {
            let start = bytes.len() - end;
            bytes[start..].fill(HIDDEN);
        }
        if let Some(end) = pieces().find(|size| bytes.starts_with(&key[key.len() - size..])) {
            bytes[..end].fill(HIDDEN);
        }
    }
}
