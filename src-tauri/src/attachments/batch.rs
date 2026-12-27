use std::fmt::{self, Display, Formatter};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct PickerRequestId(String);

#[derive(Debug)]
pub(crate) struct InvalidPickerRequestId;

impl std::fmt::Display for InvalidPickerRequestId {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        out.write_str("picker request ID must be p- followed by a canonical UUID")
    }
}

impl std::error::Error for InvalidPickerRequestId {}

impl TryFrom<String> for PickerRequestId {
    type Error = InvalidPickerRequestId;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let uuid = value.strip_prefix("p-").ok_or(InvalidPickerRequestId)?;
        if !canonical_uuid(uuid) {
            return Err(InvalidPickerRequestId);
        }
        Ok(Self(value))
    }
}

fn canonical_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
            }
        })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(super) struct Batch(String);

impl Batch {
    pub(super) fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(format!("b{}", NEXT.fetch_add(1, Ordering::Relaxed)))
    }

    pub(super) fn picked(request_id: PickerRequestId) -> Self {
        Self(request_id.0)
    }
}

impl Display for Batch {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_request_ids_validate_command_arguments_before_any_picker_call() {
        let request_id: PickerRequestId =
            serde_json::from_str(r#""p-01234567-89ab-cdef-0123-456789abcdef""#)
                .expect("canonical picker request ID");
        let batch = Batch::picked(request_id);
        assert_eq!(batch.to_string(), "p-01234567-89ab-cdef-0123-456789abcdef");
        assert!(serde_json::from_str::<PickerRequestId>(r#""b1""#).is_err());
        assert!(serde_json::from_str::<PickerRequestId>(
            r#""p-01234567-89AB-cdef-0123-456789abcdef""#
        )
        .is_err());
        assert!(serde_json::from_str::<PickerRequestId>(
            r#""p-01234567-89ab-cdef-0123-456789abcdef-extra""#
        )
        .is_err());
    }

    #[test]
    fn every_minted_name_is_its_own_and_none_is_empty() {
        let minted: Vec<Batch> = (0..64).map(|_| Batch::next()).collect();

        for (index, batch) in minted.iter().enumerate() {
            assert!(!batch.to_string().is_empty());
            assert!(
                !minted[index + 1..].contains(batch),
                "{batch} was minted twice"
            );
        }
    }

    #[test]
    fn a_name_is_written_down_as_the_text_the_panel_reads() {
        let batch = Batch::next();

        assert_eq!(
            serde_json::to_string(&batch).expect("a name serializes"),
            format!("\"{batch}\"")
        );
    }
}
