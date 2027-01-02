use nessa_changes::application::GuideShape;
use nessa_changes::domain::GuideOutline;
use serde_json::{json, Value};

fn sessions_schema() -> &'static Value {
    static SCHEMA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    SCHEMA.get_or_init(|| {
        nessa_product_values::schema::area_schema(
            "sessions",
            nessa_contract_sessions::schema::SCHEMA_JSON,
        )
    })
}

pub struct SchemaGuideShape {
    validator: jsonschema::Validator,
}

impl SchemaGuideShape {
    pub fn new() -> Self {
        let schema = sessions_schema();
        let root = json!({
            "$ref": "#/$defs/ChangeGuide",
            "$defs": schema["$defs"].clone(),
        });
        let validator = jsonschema::options()
            .offline()
            .with_keyword("x-utf8MaxBytes", utf8_max_bytes)
            .build(&root)
            .expect("ChangeGuide compiles");
        Self { validator }
    }
}

impl Default for SchemaGuideShape {
    fn default() -> Self {
        Self::new()
    }
}

impl GuideShape for SchemaGuideShape {
    fn accepts(&self, guide: &Value) -> bool {
        self.validator.is_valid(guide)
    }

    fn outline(&self, guide: &Value) -> Option<GuideOutline> {
        super::outline::outline(guide)
    }
}

pub fn guide_input_schema() -> Value {
    let schema = sessions_schema();
    inline(&schema["$defs"]["ChangeGuide"], &schema["$defs"])
}

fn inline(shape: &Value, defs: &Value) -> Value {
    match shape {
        Value::Object(fields) => {
            if let Some(name) = fields
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|path| path.strip_prefix("#/$defs/"))
            {
                let mut resolved = inline(&defs[name], defs);
                if let (Some(described), Value::Object(target)) =
                    (fields.get("description"), &mut resolved)
                {
                    target.insert("description".into(), described.clone());
                }
                return resolved;
            }
            Value::Object(
                fields
                    .iter()
                    .filter(|(key, value)| {
                        if key.as_str() == "x-utf8MaxBytes" {
                            return false;
                        }
                        if key.as_str() == "pattern"
                            && value.as_str().is_some_and(|pattern| {
                                pattern.contains("(?!")
                                    || pattern.contains("(?=")
                                    || pattern.contains("(?<")
                            })
                        {
                            return false;
                        }
                        true
                    })
                    .map(|(key, value)| (key.clone(), inline(value, defs)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| inline(item, defs)).collect()),
        other => other.clone(),
    }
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

fn utf8_max_bytes<'a>(
    _: &'a serde_json::Map<String, Value>,
    value: &'a Value,
    _: jsonschema::paths::Location,
) -> Result<Box<dyn for<'i> jsonschema::Keyword<'i>>, jsonschema::ValidationError<'a>> {
    let bound = value
        .as_u64()
        .and_then(|bound| usize::try_from(bound).ok())
        .ok_or_else(|| jsonschema::ValidationError::custom("x-utf8MaxBytes is a count"))?;
    Ok(Box::new(Utf8MaxBytes(bound)))
}

#[cfg(test)]
#[path = "../../tests/changes_wire/guide_shape.rs"]
mod tests;
