use std::{collections::BTreeMap, fmt, marker::PhantomData};

use serde::{
    de::{Error, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use serde_json::Value;

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct NamedOnce<T>(pub(super) BTreeMap<String, T>);

impl<T> Default for NamedOnce<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> NamedOnce<T> {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn named_once<'de, T, M>(mut members: M) -> Result<BTreeMap<String, T>, M::Error>
where
    T: Deserialize<'de>,
    M: MapAccess<'de>,
{
    let mut named = BTreeMap::new();
    while let Some(name) = members.next_key::<String>()? {
        if named.contains_key(&name) {
            return Err(M::Error::custom("a name is given twice"));
        }
        named.insert(name, members.next_value()?);
    }
    Ok(named)
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for NamedOnce<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Members<T> {
            type Value = NamedOnce<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object that gives each name once")
            }

            fn visit_map<M: MapAccess<'de>>(self, members: M) -> Result<Self::Value, M::Error> {
                named_once(members).map(NamedOnce)
            }
        }

        deserializer.deserialize_map(Members(PhantomData))
    }
}

#[derive(Serialize)]
#[serde(transparent)]
pub(super) struct Plain(pub(super) Value);

impl<'de> Deserialize<'de> for Plain {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AnyValue;

        impl<'de> Visitor<'de> for AnyValue {
            type Value = Plain;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON value")
            }

            fn visit_unit<E>(self) -> Result<Plain, E> {
                Ok(Plain(Value::Null))
            }

            fn visit_bool<E>(self, value: bool) -> Result<Plain, E> {
                Ok(Plain(value.into()))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Plain, E> {
                Ok(Plain(value.into()))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Plain, E> {
                Ok(Plain(value.into()))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Plain, E> {
                Ok(Plain(value.into()))
            }

            fn visit_str<E>(self, value: &str) -> Result<Plain, E> {
                Ok(Plain(value.into()))
            }

            fn visit_seq<S: SeqAccess<'de>>(self, mut items: S) -> Result<Plain, S::Error> {
                let mut values = Vec::new();
                while let Some(Plain(value)) = items.next_element()? {
                    values.push(value);
                }
                Ok(Plain(values.into()))
            }

            fn visit_map<M: MapAccess<'de>>(self, members: M) -> Result<Plain, M::Error> {
                let named = named_once(members)?.into_iter();
                let members = named.map(|(name, Plain(value))| (name, value));
                Ok(Plain(Value::Object(members.collect())))
            }
        }

        deserializer.deserialize_any(AnyValue)
    }
}
