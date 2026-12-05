//! The one way auth adapters read JSON an identity provider sent: objects
//! with unique keys at every depth, within an item budget. A repeated key is
//! contradictory evidence (a token naming two roles), so the whole answer is
//! refused rather than one copy chosen.
use serde::de::{
    DeserializeOwned, DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor,
};
use serde_json::{Map, Number, Value};
use std::fmt;

const MAX_ITEMS: usize = 65_536;

/// Decode `bytes`; `None` for malformed JSON, trailing content, a repeated
/// object key at any depth, or more items than the budget.
pub fn decode(bytes: &[u8]) -> Option<Value> {
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let mut budget = MAX_ITEMS;
    let value = Unique(&mut budget).deserialize(&mut decoder).ok()?;
    decoder.end().ok()?;
    Some(value)
}

/// [`decode`], then read the value as `T`.
pub fn decode_as<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    serde_json::from_value(decode(bytes)?).ok()
}

fn take<E: Error>(budget: &mut usize) -> Result<(), E> {
    *budget = budget
        .checked_sub(1)
        .ok_or_else(|| E::custom("JSON item limit exceeded"))?;
    Ok(())
}

struct Unique<'a>(&'a mut usize);

impl<'de> DeserializeSeed<'de> for Unique<'_> {
    type Value = Value;
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        take(self.0)?;
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Unique<'_> {
    type Value = Value;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("bounded JSON with unique object keys")
    }
    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        Ok(Value::Number(value.into()))
    }
    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        Number::from_f64(value)
            .map(Value::Number)
            .ok_or_else(|| E::custom("invalid JSON number"))
    }
    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.into()))
    }
    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(Unique(&mut *self.0))? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut values = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            take(self.0)?;
            if values.contains_key(&key) {
                return Err(A::Error::custom("duplicate JSON object key"));
            }
            let value = map.next_value_seed(Unique(&mut *self.0))?;
            values.insert(key, value);
        }
        Ok(Value::Object(values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_key_at_any_depth_is_refused_in_either_order_and_even_when_equal() {
        for text in [
            r#"{"role":"member","role":"admin"}"#,
            r#"{"role":"admin","role":"member"}"#,
            r#"{"role":"admin","role":"admin"}"#,
            r#"{"org":{"id":"a","id":"b"}}"#,
            r#"{"keys":[{"kid":"a","kid":"b"}]}"#,
        ] {
            assert_eq!(decode(text.as_bytes()), None, "{text}");
        }
        assert!(decode(br#"{"role":"admin","org":{"id":"a"},"keys":[{"kid":"a"}]}"#).is_some());
        assert_eq!(decode(br#"{"a":1} {"a":2}"#), None);
        let wide = format!("[{}]", vec!["0"; MAX_ITEMS + 1].join(","));
        assert_eq!(decode(wide.as_bytes()), None);
    }

    #[test]
    fn provider_adapters_read_provider_json_only_through_this_module() {
        for (file, source) in [
            ("oidc/jwt.rs", include_str!("oidc/jwt.rs")),
            ("oidc/mod.rs", include_str!("oidc/mod.rs")),
            ("workos/mod.rs", include_str!("workos/mod.rs")),
        ] {
            for direct in [
                "serde_json::from_slice",
                "serde_json::from_str",
                "serde_json::from_reader",
            ] {
                assert!(
                    !source.contains(direct),
                    "{file} calls {direct}; use provider_json"
                );
            }
        }
    }
}
