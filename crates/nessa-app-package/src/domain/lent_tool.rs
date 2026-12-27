use std::collections::{BTreeMap, BTreeSet};

use nessa_types::hidden_text::hidden_character;
use serde_json::{Map, Value};

use super::static_package::PackageError;

pub const MAX_TOOLS: usize = 16;
pub const MAX_TOOL_INPUTS: usize = 16;
pub const MAX_TOOL_NAME_BYTES: usize = 32;
pub const MAX_TOOL_DESCRIPTION_CHARS: usize = 400;
const MAX_PARAM_NAME_BYTES: usize = 64;
const MAX_METHOD_BYTES: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputType {
    String,
    Number,
    Integer,
    Boolean,
}

impl InputType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
        }
    }

    fn from_declaration(value: &str) -> Option<Self> {
        [Self::String, Self::Number, Self::Integer, Self::Boolean]
            .into_iter()
            .find(|kind| kind.as_str() == value)
    }

    fn takes(self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Number => value.is_number(),
            Self::Integer => value.is_i64() || value.is_u64(),
            Self::Boolean => value.is_boolean(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolInput {
    pub kind: InputType,
    pub description: String,
    pub optional: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LentTool {
    name: String,
    description: String,
    input: BTreeMap<String, ToolInput>,
    method: String,
    params: Map<String, Value>,
    at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputRefused {
    NotTaken(String),
    Missing(String),
    WrongType(String, InputType),
    NoPlace,
}

impl LentTool {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn input(&self) -> &BTreeMap<String, ToolInput> {
        &self.input
    }

    pub fn method(&self) -> &str {
        &self.method
    }

    pub fn needs_place(&self) -> bool {
        self.at.is_some()
    }

    pub fn params(
        &self,
        place: Option<&str>,
        added: Map<String, Value>,
    ) -> Result<Map<String, Value>, InputRefused> {
        for (name, value) in &added {
            let Some(input) = self.input.get(name) else {
                return Err(InputRefused::NotTaken(name.clone()));
            };
            if !input.kind.takes(value) {
                return Err(InputRefused::WrongType(name.clone(), input.kind));
            }
        }
        if let Some((name, _)) = self
            .input
            .iter()
            .find(|(name, input)| !input.optional && !added.contains_key(*name))
        {
            return Err(InputRefused::Missing(name.clone()));
        }
        let mut params = added;
        params.extend(self.params.clone());
        if let Some(at) = &self.at {
            let place = place.ok_or(InputRefused::NoPlace)?;
            params.insert(at.clone(), Value::String(place.to_owned()));
        }
        Ok(params)
    }
}

pub(crate) struct InputDeclaration {
    pub kind: String,
    pub description: String,
    pub optional: bool,
}

pub(crate) struct ToolDeclaration {
    pub name: String,
    pub description: String,
    pub input: BTreeMap<String, InputDeclaration>,
    pub method: String,
    pub params: Map<String, Value>,
    pub at: Option<String>,
}

pub(super) fn validate_tools(
    declared: Vec<ToolDeclaration>,
    names: &mut BTreeSet<String>,
) -> Result<Vec<LentTool>, PackageError> {
    if declared.is_empty() || declared.len() > MAX_TOOLS {
        return Err(PackageError::InvalidTools);
    }
    declared
        .into_iter()
        .map(|tool| {
            let tool = validated(tool).ok_or(PackageError::InvalidTools)?;
            if names.insert(tool.name.clone()) {
                Ok(tool)
            } else {
                Err(PackageError::InvalidTools)
            }
        })
        .collect()
}

fn validated(tool: ToolDeclaration) -> Option<LentTool> {
    let sent = tool.params.keys().chain(&tool.at).chain(tool.input.keys());
    let mut seen = BTreeSet::new();
    let each_once = sent
        .into_iter()
        .all(|name| valid_param(name) && seen.insert(name));
    if !each_once
        || !valid_name(&tool.name)
        || !valid_description(&tool.description)
        || !valid_method(&tool.method)
        || tool.input.len() > MAX_TOOL_INPUTS
    {
        return None;
    }
    let input = tool
        .input
        .into_iter()
        .map(|(name, input)| {
            let kind = InputType::from_declaration(&input.kind)?;
            valid_description(&input.description).then_some((
                name,
                ToolInput {
                    kind,
                    description: input.description,
                    optional: input.optional,
                },
            ))
        })
        .collect::<Option<_>>()?;
    Some(LentTool {
        name: tool.name,
        description: tool.description,
        input,
        method: tool.method,
        params: tool.params,
        at: tool.at,
    })
}

fn valid_name(name: &str) -> bool {
    name.len() <= MAX_TOOL_NAME_BYTES
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn valid_param(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_PARAM_NAME_BYTES
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

fn valid_method(method: &str) -> bool {
    method.len() <= MAX_METHOD_BYTES
        && method.split_once('.').is_some_and(|(group, call)| {
            [group, call].iter().all(|word| {
                !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
        })
}

fn valid_description(text: &str) -> bool {
    !text.is_empty()
        && text.trim() == text
        && text.chars().count() <= MAX_TOOL_DESCRIPTION_CHARS
        && !text.chars().any(hidden_character)
}
