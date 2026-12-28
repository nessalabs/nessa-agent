use serde_json::{json, Map, Value};

use crate::domain::lent_tool::{Given, InputRefused, LentTool, SentAs};

pub fn lent_call_params(
    tool: &LentTool,
    place: Option<&str>,
    added: Map<String, Value>,
) -> Result<Map<String, Value>, InputRefused> {
    let given = added
        .iter()
        .map(|(name, value)| (name.as_str(), given(value)))
        .collect();
    let placed = tool.placed(place, &given)?;
    let mut params = Map::new();
    for (name, value) in added {
        match tool.input().get(&name).map(|input| &input.sent_as) {
            Some(SentAs::Param(param)) => {
                params.insert(param.clone(), value);
            }
            Some(SentAs::PartOf { param, part }) => {
                let whole = params.entry(param.clone()).or_insert_with(|| json!({}));
                whole[part] = value;
            }
            None => return Err(InputRefused::NotTaken(name)),
        }
    }
    for (name, json) in tool.fixed() {
        let value = serde_json::from_str(json).expect("a declared value was written as JSON");
        params.insert(name.clone(), value);
    }
    if let Some((name, place)) = placed {
        params.insert(name.to_owned(), Value::String(place.to_owned()));
    }
    Ok(params)
}

fn given(value: &Value) -> Given {
    match value {
        Value::String(_) => Given::Text,
        Value::Bool(_) => Given::Truth,
        Value::Number(number) if number.is_i64() || number.is_u64() => Given::Whole,
        Value::Number(_) => Given::Fraction,
        Value::Null | Value::Array(_) | Value::Object(_) => Given::Other,
    }
}
