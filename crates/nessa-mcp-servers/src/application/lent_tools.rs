use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

pub const LENT_TOOLS_SERVER: &str = "nessa-beside";
pub const LIST_LENT_TOOLS: &str = "list";
pub const USE_LENT_TOOL: &str = "use";

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct LentToolsListed {
    pub tools: Vec<LentToolWords>,
}

pub fn lent_tool_named<'a>(
    name: &str,
    lent: impl Iterator<Item = &'a str> + Clone,
) -> Option<usize> {
    if let Some(full) = lent.clone().position(|one| one == name) {
        return Some(full);
    }
    let mut own = lent
        .enumerate()
        .filter(|(_, one)| one.split_once('/').is_some_and(|(_, own)| own == name));
    let (found, _) = own.next()?;
    own.next().is_none().then_some(found)
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LentToolWords {
    pub name: String,
    pub description: String,
    pub input: Vec<LentToolInputWords>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LentToolInputWords {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub description: String,
    pub optional: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LentToolUse {
    pub name: String,
    #[serde(default)]
    pub input: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct LentToolAnswer {
    pub answer: Value,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LentToolsFailure {
    Unreachable,
    PassEnded,
    AnswerTooLarge,
    Refused { code: String, message: String },
}

impl fmt::Display for LentToolsFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable => f.write_str("Nessa did not answer"),
            Self::PassEnded => f.write_str("this shell's chat session has ended"),
            Self::AnswerTooLarge => f.write_str("the answer is too large to show"),
            Self::Refused { code, message } if message.is_empty() => f.write_str(code),
            Self::Refused { code, message } => write!(f, "{code}: {message}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_lent_002_a_tools_own_name_is_enough_while_no_other_has_it() {
        let lent = ["nessa/look", "nessa/tap", "phones/tap", "phones/home"];
        let named = |name| lent_tool_named(name, lent.into_iter());
        assert_eq!(named("nessa/look"), Some(0));
        assert_eq!(named("look"), Some(0));
        assert_eq!(named("home"), Some(3));
        assert_eq!(named("phones/tap"), Some(2));
        assert_eq!(named("tap"), None);
        assert_eq!(named("nessa/home"), None);
        assert_eq!(named(""), None);
    }
}
