use serde::{Deserialize, Deserializer};

#[allow(missing_docs)]
pub fn present<'de, Value, Source>(source: Source) -> Result<Option<Value>, Source::Error>
where
    Value: Deserialize<'de>,
    Source: Deserializer<'de>,
{
    Value::deserialize(source).map(Some)
}
