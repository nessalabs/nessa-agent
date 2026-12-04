use std::fmt;

use super::{Epoch, IdentityError};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct StoreIncarnation([u8; 16]);

const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

impl StoreIncarnation {
    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    pub fn parse(text: &str) -> Result<Self, IdentityError> {
        let refused = IdentityError::NotAnIncarnation;
        let groups: Vec<&str> = text.split('-').collect();
        if groups.len() != GROUPS.len()
            || groups
                .iter()
                .zip(GROUPS)
                .any(|(group, width)| group.len() != width)
        {
            return Err(refused);
        }
        let digits: Vec<u8> = groups.concat().into_bytes();
        let mut bytes = [0u8; 16];
        for (index, pair) in digits.chunks(2).enumerate() {
            let high = hex_value(pair[0]).ok_or(refused)?;
            let low = hex_value(pair[1]).ok_or(refused)?;
            bytes[index] = high << 4 | low;
        }
        Ok(Self(bytes))
    }

    pub fn prefix8(&self) -> String {
        self.to_string()[..8].to_owned()
    }
}

fn hex_value(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for StoreIncarnation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut start = 0;
        for (index, width) in GROUPS.iter().enumerate() {
            if index > 0 {
                formatter.write_str("-")?;
            }
            for byte in &self.0[start / 2..(start + width) / 2] {
                write!(formatter, "{byte:02x}")?;
            }
            start += width;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LeaseTerm {
    pub store: StoreIncarnation,
    pub epoch: Epoch,
}
