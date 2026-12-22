use crate::domain::record::{RecordInputError, RecordValue};

pub fn read_record_value(json: impl Into<String>) -> Result<RecordValue, RecordInputError> {
    let value = RecordValue::of_json(json.into())?;
    serde_json::from_str::<serde_json::Value>(value.as_str())
        .map_err(|_| RecordInputError::Value)?;
    Ok(value)
}
