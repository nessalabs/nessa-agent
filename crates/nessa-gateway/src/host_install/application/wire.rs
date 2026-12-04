use nessa_host_core::install::{Refusal, VersionName};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) trait Wire {
    fn wire(&self) -> Value;
}

impl Wire for VersionName {
    fn wire(&self) -> Value {
        Value::String(self.as_str().to_owned())
    }
}

impl Wire for Refusal {
    fn wire(&self) -> Value {
        Value::String(self.code().to_owned())
    }
}

impl<T: Wire> Wire for &T {
    fn wire(&self) -> Value {
        (**self).wire()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn wire(&self) -> Value {
        self.as_ref().map_or(Value::Null, Wire::wire)
    }
}

impl<T: Wire> Wire for [T] {
    fn wire(&self) -> Value {
        Value::Array(self.iter().map(Wire::wire).collect())
    }
}

impl<T: Wire> Wire for Vec<T> {
    fn wire(&self) -> Value {
        self.as_slice().wire()
    }
}

impl<T: Wire> Wire for BTreeSet<T> {
    fn wire(&self) -> Value {
        Value::Array(self.iter().map(Wire::wire).collect())
    }
}
