use std::collections::{BTreeMap, BTreeSet};

use nessa_types::hidden_text::hidden_character;

use super::static_package::PackageError;
use super::view::{AppView, MAX_VIEWS};

pub const MAX_TOOLS: usize = 16;
pub const MAX_PACKAGE_TOOLS: usize = 80;
const _: () = assert!(MAX_PACKAGE_TOOLS == MAX_TOOLS * (MAX_VIEWS + 1));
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

    fn takes(self, given: Given) -> bool {
        match self {
            Self::String => given == Given::Text,
            Self::Number => matches!(given, Given::Whole | Given::Fraction),
            Self::Integer => given == Given::Whole,
            Self::Boolean => given == Given::Truth,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Given {
    Text,
    Whole,
    Fraction,
    Truth,
    Other,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ToolInput {
    pub kind: InputType,
    pub description: String,
    pub optional: bool,
    pub(crate) sent_as: SentAs,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum SentAs {
    Param(String),
    PartOf { param: String, part: String },
}

impl SentAs {
    fn declared(name: &str, sent_as: Option<String>) -> Option<Self> {
        let sent = match sent_as.as_deref() {
            None => Self::Param(name.to_owned()),
            Some(path) => match path.split_once('.') {
                None => Self::Param(path.to_owned()),
                Some((param, part)) => Self::PartOf {
                    param: param.to_owned(),
                    part: part.to_owned(),
                },
            },
        };
        let valid = match &sent {
            Self::Param(param) => valid_param(param),
            Self::PartOf { param, part } => valid_param(param) && valid_param(part),
        };
        valid.then_some(sent)
    }

    fn param(&self) -> &str {
        match self {
            Self::Param(param) | Self::PartOf { param, .. } => param,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LentTool {
    name: String,
    description: String,
    input: BTreeMap<String, ToolInput>,
    method: String,
    fixed: BTreeMap<String, String>,
    at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InputRefused {
    NotTaken(String),
    Missing(String),
    WrongType(String, InputType),
    NoPlace,
}

impl std::fmt::Display for InputRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotTaken(name) => write!(f, "the tool takes no `{name}`"),
            Self::Missing(name) => write!(f, "`{name}` is missing"),
            Self::WrongType(name, kind) => write!(f, "`{name}` must be of type {}", kind.as_str()),
            Self::NoPlace => f.write_str("the tool has no place to act on now"),
        }
    }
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

    pub(crate) fn fixed(&self) -> &BTreeMap<String, String> {
        &self.fixed
    }

    pub(crate) fn placed<'a>(
        &'a self,
        place: Option<&'a str>,
        given: &BTreeMap<&str, Given>,
    ) -> Result<Option<(&'a str, &'a str)>, InputRefused> {
        for (name, value) in given {
            let Some(input) = self.input.get(*name) else {
                return Err(InputRefused::NotTaken((*name).to_owned()));
            };
            if !input.kind.takes(*value) {
                return Err(InputRefused::WrongType((*name).to_owned(), input.kind));
            }
        }
        if let Some((name, _)) = self
            .input
            .iter()
            .find(|(name, input)| !input.optional && !given.contains_key(name.as_str()))
        {
            return Err(InputRefused::Missing(name.clone()));
        }
        match (&self.at, place) {
            (None, _) => Ok(None),
            (Some(_), None) => Err(InputRefused::NoPlace),
            (Some(at), Some(place)) => Ok(Some((at, place))),
        }
    }
}

pub(crate) struct InputDeclaration {
    pub kind: String,
    pub description: String,
    pub optional: bool,
    pub sent_as: Option<String>,
}

pub(crate) struct ToolDeclaration {
    pub name: String,
    pub description: String,
    pub input: BTreeMap<String, InputDeclaration>,
    pub method: String,
    pub fixed: BTreeMap<String, String>,
    pub at: Option<String>,
}

pub(crate) fn validate_tools(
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

pub(crate) fn validate_tools_everywhere(
    declared: Option<Vec<ToolDeclaration>>,
    views: &[AppView],
) -> Result<Vec<LentTool>, PackageError> {
    let Some(declared) = declared else {
        return Ok(Vec::new());
    };
    let of_views = views.iter().flat_map(AppView::tools);
    let mut names = of_views.map(|tool| tool.name.clone()).collect();
    let tools = validate_tools(declared, &mut names)?;
    if tools.iter().any(LentTool::needs_place) {
        return Err(PackageError::InvalidTools);
    }
    Ok(tools)
}

fn validated(tool: ToolDeclaration) -> Option<LentTool> {
    if !valid_name(&tool.name)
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
            let sent_as = SentAs::declared(&name, input.sent_as)?;
            let kind = InputType::from_declaration(&input.kind)?;
            (valid_param(&name) && valid_description(&input.description)).then_some((
                name,
                ToolInput {
                    kind,
                    description: input.description,
                    optional: input.optional,
                    sent_as,
                },
            ))
        })
        .collect::<Option<BTreeMap<_, ToolInput>>>()?;
    let fixed = tool.fixed.keys().chain(&tool.at).cloned();
    let sent = fixed.map(|param| valid_param(&param).then_some(SentAs::Param(param)));
    let sent: Vec<_> = sent
        .chain(input.values().map(|input| Some(input.sent_as.clone())))
        .collect::<Option<_>>()?;
    if !each_sent_once(&sent) {
        return None;
    }
    Some(LentTool {
        name: tool.name,
        description: tool.description,
        input,
        method: tool.method,
        fixed: tool.fixed,
        at: tool.at,
    })
}

fn each_sent_once(sent: &[SentAs]) -> bool {
    let mut seen = BTreeSet::new();
    let whole: BTreeSet<_> = sent
        .iter()
        .filter(|one| matches!(one, SentAs::Param(_)))
        .map(SentAs::param)
        .collect();
    sent.iter().all(|one| {
        let split = matches!(one, SentAs::PartOf { .. });
        seen.insert(one) && !(split && whole.contains(one.param()))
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
