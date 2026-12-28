use crate::SqlError;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

pub trait ToSql {
    fn to_value(&self) -> Result<Value, SqlError>;
}

pub trait FromSql: Sized {
    fn from_value(value: &Value) -> Result<Self, SqlError>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row(pub(crate) Vec<Value>);

impl Row {
    pub fn get<T: FromSql>(&self, index: usize) -> Result<T, SqlError> {
        let value = self
            .0
            .get(index)
            .ok_or_else(|| SqlError::Invalid(format!("no column {index}")))?;
        T::from_value(value)
    }

    pub fn value(&self, index: usize) -> Option<&Value> {
        self.0.get(index)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn integer<T: TryFrom<i64>>(value: &Value, kind: &str) -> Result<T, SqlError> {
    match value {
        Value::Integer(number) => T::try_from(*number)
            .map_err(|_| SqlError::Conversion(format!("{number} is not a {kind}"))),
        other => Err(SqlError::Conversion(format!("{other:?} is not a {kind}"))),
    }
}

macro_rules! integers {
    ($($kind:ty),*) => {$(
        impl ToSql for $kind {
            fn to_value(&self) -> Result<Value, SqlError> {
                i64::try_from(*self)
                    .map(Value::Integer)
                    .map_err(|_| SqlError::Conversion(format!("{self} does not fit a stored integer")))
            }
        }
        impl FromSql for $kind {
            fn from_value(value: &Value) -> Result<Self, SqlError> {
                integer(value, stringify!($kind))
            }
        }
    )*};
}

integers!(i64, i32, i16, i8, u64, u32, u16, u8, usize);

impl ToSql for bool {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Integer(i64::from(*self)))
    }
}

impl FromSql for bool {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        match integer::<i64>(value, "bool")? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(SqlError::Conversion(format!("{other} is not a bool"))),
        }
    }
}

impl ToSql for f64 {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Real(*self))
    }
}

impl FromSql for f64 {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        match value {
            Value::Real(number) => Ok(*number),
            Value::Integer(number) => Ok(*number as f64),
            other => Err(SqlError::Conversion(format!("{other:?} is not a real"))),
        }
    }
}

impl ToSql for str {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Text(self.to_owned()))
    }
}

impl ToSql for String {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Text(self.clone()))
    }
}

impl FromSql for String {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        match value {
            Value::Text(text) => Ok(text.clone()),
            other => Err(SqlError::Conversion(format!("{other:?} is not text"))),
        }
    }
}

impl ToSql for [u8] {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Blob(self.to_vec()))
    }
}

impl ToSql for Vec<u8> {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(Value::Blob(self.clone()))
    }
}

impl FromSql for Vec<u8> {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        match value {
            Value::Blob(bytes) => Ok(bytes.clone()),
            other => Err(SqlError::Conversion(format!("{other:?} is not bytes"))),
        }
    }
}

impl ToSql for Value {
    fn to_value(&self) -> Result<Value, SqlError> {
        Ok(self.clone())
    }
}

impl FromSql for Value {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        Ok(value.clone())
    }
}

impl<T: ToSql> ToSql for Option<T> {
    fn to_value(&self) -> Result<Value, SqlError> {
        match self {
            Some(value) => value.to_value(),
            None => Ok(Value::Null),
        }
    }
}

impl<T: FromSql> FromSql for Option<T> {
    fn from_value(value: &Value) -> Result<Self, SqlError> {
        match value {
            Value::Null => Ok(None),
            other => T::from_value(other).map(Some),
        }
    }
}

impl<T: ToSql + ?Sized> ToSql for &T {
    fn to_value(&self) -> Result<Value, SqlError> {
        (**self).to_value()
    }
}

pub(crate) fn values(params: &[&dyn ToSql]) -> Result<Vec<Value>, SqlError> {
    params.iter().map(|param| param.to_value()).collect()
}
