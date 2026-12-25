use std::fmt;

use serde::{
    de::{Error, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};

/// The params of a method that takes none: an empty object and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct NoParams {}

impl<'de> Deserialize<'de> for NoParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(EmptyObject)
    }
}

struct EmptyObject;

impl<'de> Visitor<'de> for EmptyObject {
    type Value = NoParams;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an empty object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut fields: A) -> Result<NoParams, A::Error> {
        match fields.next_key::<String>()? {
            None => Ok(NoParams {}),
            Some(field) => Err(A::Error::custom(format_args!("unexpected field {field}"))),
        }
    }
}
