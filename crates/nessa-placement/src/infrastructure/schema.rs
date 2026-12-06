use regex::Regex;
use serde_json::{Map, Value};
use std::sync::OnceLock;

const ROUTER: &str = include_str!("../../../../protocol/router/v1.json");

pub struct Schema {
    definitions: Map<String, Value>,
}

pub fn router() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| Schema::read(ROUTER).expect("protocol/router/v1.json is a schema"))
}

impl Schema {
    pub fn read(text: &str) -> Result<Self, String> {
        let root: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        match root.get("$defs") {
            Some(Value::Object(definitions)) => Ok(Self {
                definitions: definitions.clone(),
            }),
            _ => Err("a schema has $defs".into()),
        }
    }

    pub fn accepts(&self, definition: &str, value: &Value) -> Result<(), String> {
        let node = self
            .definitions
            .get(definition)
            .ok_or_else(|| format!("no definition {definition}"))?;
        self.check(node, value)
    }

    fn check(&self, node: &Value, value: &Value) -> Result<(), String> {
        let Value::Object(rules) = node else {
            return Err("a schema node is an object".into());
        };
        for (rule, argument) in rules {
            self.rule(rule, argument, rules, value)?;
        }
        Ok(())
    }

    fn rule(
        &self,
        rule: &str,
        argument: &Value,
        rules: &Map<String, Value>,
        value: &Value,
    ) -> Result<(), String> {
        let refuse = |what: &str| Err(format!("{what}: {rule}"));
        match (rule, argument, value) {
            ("description" | "title" | "$comment", _, _) => Ok(()),
            ("$ref", Value::String(path), _) => match path.strip_prefix("#/$defs/") {
                Some(name) => self.accepts(name, value),
                None => refuse("unsupported"),
            },
            ("oneOf", Value::Array(options), _) => {
                let matching = options
                    .iter()
                    .filter(|option| self.check(option, value).is_ok())
                    .count();
                if matching == 1 {
                    Ok(())
                } else {
                    refuse("refused")
                }
            }
            ("type", Value::String(name), _) => {
                let fits = match name.as_str() {
                    "object" => value.is_object(),
                    "array" => value.is_array(),
                    "string" => value.is_string(),
                    "boolean" => value.is_boolean(),
                    "null" => value.is_null(),
                    "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
                    _ => return refuse("unsupported"),
                };
                if fits {
                    Ok(())
                } else {
                    refuse("refused")
                }
            }
            ("const", constant, _) if constant == value => Ok(()),
            ("const", _, _) => refuse("refused"),
            ("enum", Value::Array(allowed), _) if allowed.contains(value) => Ok(()),
            ("enum", Value::Array(_), _) => refuse("refused"),
            ("pattern", Value::String(pattern), Value::String(text)) => {
                let pattern = Regex::new(pattern).map_err(|error| error.to_string())?;
                if pattern.is_match(text) {
                    Ok(())
                } else {
                    refuse("refused")
                }
            }
            ("minLength" | "maxLength", limit, Value::String(text)) => {
                let length = text.encode_utf16().count() as u64;
                self.bounded(rule, limit, length as f64)
            }
            ("minimum" | "maximum", limit, Value::Number(number)) => {
                self.bounded(rule, limit, number.as_f64().unwrap_or(f64::NAN))
            }
            ("minItems" | "maxItems", limit, Value::Array(items)) => {
                self.bounded(rule, limit, items.len() as f64)
            }
            ("items", each, Value::Array(items)) => {
                items.iter().try_for_each(|item| self.check(each, item))
            }
            ("required", Value::Array(names), Value::Object(fields)) => {
                let present = names
                    .iter()
                    .all(|name| name.as_str().is_some_and(|name| fields.contains_key(name)));
                if present {
                    Ok(())
                } else {
                    refuse("refused")
                }
            }
            ("properties", Value::Object(properties), Value::Object(fields)) => fields
                .iter()
                .filter_map(|(name, field)| Some((properties.get(name)?, field)))
                .try_for_each(|(property, field)| self.check(property, field)),
            ("additionalProperties", Value::Bool(false), Value::Object(fields)) => {
                let known = match rules.get("properties") {
                    Some(Value::Object(properties)) => {
                        fields.keys().all(|name| properties.contains_key(name))
                    }
                    _ => fields.is_empty(),
                };
                if known {
                    Ok(())
                } else {
                    refuse("refused")
                }
            }
            (
                "pattern" | "minLength" | "maxLength" | "minimum" | "maximum" | "minItems"
                | "maxItems" | "items" | "required" | "properties",
                _,
                _,
            )
            | ("additionalProperties", Value::Bool(false), _) => Ok(()),
            _ => refuse("unsupported"),
        }
    }

    fn bounded(&self, rule: &str, limit: &Value, measured: f64) -> Result<(), String> {
        let limit = limit
            .as_f64()
            .ok_or_else(|| format!("unsupported: {rule}"))?;
        let within = if rule.starts_with("min") {
            measured >= limit
        } else {
            measured <= limit
        };
        if within {
            Ok(())
        } else {
            Err(format!("refused: {rule}"))
        }
    }
}
