use serde_json::{Map, Value};

pub fn compile(
    schema: &Value,
) -> Result<jsonschema::Validator, jsonschema::ValidationError<'static>> {
    jsonschema::options()
        .offline()
        .with_keyword("x-utf8MaxBytes", utf8_max_bytes)
        .with_keyword("x-maxTotalBytes", max_total_bytes)
        .build(schema)
}

struct Utf8MaxBytes(usize);

impl<'i> jsonschema::Keyword<'i> for Utf8MaxBytes {
    fn validate(&self, instance: &'i Value) -> Result<(), jsonschema::ValidationError<'i>> {
        if self.is_valid(instance) {
            Ok(())
        } else {
            Err(jsonschema::ValidationError::custom(
                "exceeds the UTF-8 byte bound",
            ))
        }
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        instance.as_str().is_none_or(|text| text.len() <= self.0)
    }
}

struct MaxTotalBytes(u64);

impl<'i> jsonschema::Keyword<'i> for MaxTotalBytes {
    fn validate(&self, instance: &'i Value) -> Result<(), jsonschema::ValidationError<'i>> {
        if self.is_valid(instance) {
            Ok(())
        } else {
            Err(jsonschema::ValidationError::custom(
                "exceeds the total byte bound",
            ))
        }
    }

    fn is_valid(&self, instance: &'i Value) -> bool {
        let Some(items) = instance.as_array() else {
            return true;
        };
        let total = items.iter().fold(0_u64, |total, item| {
            total.saturating_add(item.get("size").and_then(Value::as_u64).unwrap_or(0))
        });
        total <= self.0
    }
}

fn utf8_max_bytes<'a>(
    _parent: &'a Map<String, Value>,
    value: &'a Value,
    _location: jsonschema::paths::Location,
) -> Result<Box<dyn for<'i> jsonschema::Keyword<'i>>, jsonschema::ValidationError<'a>> {
    let limit = value.as_u64().ok_or_else(|| {
        jsonschema::ValidationError::custom("x-utf8MaxBytes must be a byte count")
    })?;
    let limit = usize::try_from(limit).map_err(|_| {
        jsonschema::ValidationError::custom("x-utf8MaxBytes does not fit this process")
    })?;
    Ok(Box::new(Utf8MaxBytes(limit)))
}

fn max_total_bytes<'a>(
    _parent: &'a Map<String, Value>,
    value: &'a Value,
    _location: jsonschema::paths::Location,
) -> Result<Box<dyn for<'i> jsonschema::Keyword<'i>>, jsonschema::ValidationError<'a>> {
    let limit = value.as_u64().ok_or_else(|| {
        jsonschema::ValidationError::custom("x-maxTotalBytes must be a byte count")
    })?;
    Ok(Box::new(MaxTotalBytes(limit)))
}

#[cfg(test)]
mod tests {
    use super::compile;
    use serde_json::json;

    #[test]
    fn enforces_utf8_max_bytes() {
        let validator = compile(&json!({
            "type": "string",
            "x-utf8MaxBytes": 4
        }))
        .unwrap();
        assert!(validator.is_valid(&json!("abcd")));
        assert!(!validator.is_valid(&json!("abcde")));
        assert!(!validator.is_valid(&json!("ééé")));
    }

    #[test]
    fn enforces_max_total_bytes() {
        let validator = compile(&json!({
            "type": "array",
            "x-maxTotalBytes": 10
        }))
        .unwrap();
        assert!(validator.is_valid(&json!([{"size": 4}, {"size": 6}])));
        assert!(!validator.is_valid(&json!([{"size": 5}, {"size": 6}])));
    }
}
