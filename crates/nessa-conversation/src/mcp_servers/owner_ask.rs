//! `ask_owner`'s input: its schema and its reading as the Decision it
//! keeps. Not tied to a platform, so a host tool that asks the same Decision
//! for its own record (`ask_on_issue`, nessa-agent#1540) builds everywhere
//! the gateway does; `conversation_tools` reads its tools' input with the
//! same helpers.
use nessa_protocol::conversation::view::{
    AskEffort, AskUndo, AutoPick, OwnerAsk, OwnerAskChoice, MAX_ASK_CHOICES, MAX_ASK_DETAILS,
    MAX_ASK_DETAIL_BYTES, MAX_ASK_LABEL_BYTES, MAX_ASK_LINE_BYTES, MAX_ASK_QUESTION_BYTES,
    MIN_ASK_CHOICES,
};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};

/// Absence alone selects a default; a supplied value must have its declared type.
pub(crate) fn supplied<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
/// A published word enum takes only the word: serde would also decode a unit
/// variant from its map form, `{"allowed": null}`.
pub(crate) fn supplied_word<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let word = String::deserialize(deserializer)?;
    serde_json::from_value(Value::String(word))
        .map(Some)
        .map_err(serde::de::Error::custom)
}
/// `ask_owner`: one decision for the owner.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Ask {
    question: String,
    choices: Vec<AskChoice>,
    recommended: u8,
    reason: String,
    #[serde(default, deserialize_with = "supplied")]
    summary: Option<String>,
    #[serde(default, deserialize_with = "supplied_word")]
    auto_pick: Option<AutoPick>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AskChoice {
    label: String,
    consequence: String,
    #[serde(default, deserialize_with = "supplied_word")]
    undo: Option<AskUndo>,
    #[serde(default, deserialize_with = "supplied_word")]
    effort: Option<AskEffort>,
    #[serde(default, deserialize_with = "supplied")]
    pros: Option<Vec<String>>,
    #[serde(default, deserialize_with = "supplied")]
    cons: Option<Vec<String>>,
}
impl Ask {
    /// The ask as it is kept, under a key new to it. Its time is the
    /// service's to stamp.
    pub(crate) fn kept(self) -> Result<OwnerAsk, String> {
        let ask = OwnerAsk {
            ask_id: uuid::Uuid::new_v4().simple().to_string(),
            question: self.question.trim().to_owned(),
            choices: self
                .choices
                .into_iter()
                .map(|choice| OwnerAskChoice {
                    label: choice.label.trim().to_owned(),
                    consequence: choice.consequence.trim().to_owned(),
                    undo: choice.undo,
                    effort: choice.effort,
                    pros: trimmed(choice.pros),
                    cons: trimmed(choice.cons),
                })
                .collect(),
            recommended: self.recommended,
            reason: self.reason.trim().to_owned(),
            asked_at_ms: 0,
            access: None,
            summary: self.summary.map(|summary| summary.trim().to_owned()),
            auto_pick: self.auto_pick,
        };
        ask.check().map_err(|refusal| refusal.code().to_owned())?;
        Ok(ask)
    }
}
/// Each line trimmed; none given is none.
fn trimmed(lines: Option<Vec<String>>) -> Vec<String> {
    lines
        .unwrap_or_default()
        .into_iter()
        .map(|line| line.trim().to_owned())
        .collect()
}

/// `ask_owner`'s input schema, which a host tool that asks the same
/// Decision for its own record (`ask_on_issue`, nessa-agent#1540) extends.
pub fn owner_ask_input_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "question": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_QUESTION_BYTES},
            "choices": {
                "type": "array",
                "minItems": MIN_ASK_CHOICES,
                "maxItems": MAX_ASK_CHOICES,
                "items": {
                    "type": "object",
                    "properties": {
                        "label": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LABEL_BYTES},
                        "consequence": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "What happens if the person picks it, in one line."},
                        "undo": {"type": "string", "enum": ["easy", "costly", "no"], "description": "How hard it is to take back."},
                        "effort": {"type": "string", "enum": ["small", "medium", "large"], "description": "How much work it is."},
                        "pros": {"type": "array", "maxItems": MAX_ASK_DETAILS, "items": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_DETAIL_BYTES}, "description": "One line each for it."},
                        "cons": {"type": "array", "maxItems": MAX_ASK_DETAILS, "items": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_DETAIL_BYTES}, "description": "One line each against it."},
                    },
                    "required": ["label", "consequence"],
                    "additionalProperties": false,
                },
            },
            "recommended": {"type": "integer", "minimum": 0, "maximum": MAX_ASK_CHOICES - 1, "description": "Index into choices of the one you recommend."},
            "reason": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "Why you recommend it, in one line."},
            "summary": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "One line under the question: what it is about, readable without the chat above."},
            "autoPick": {"type": "string", "enum": ["allowed", "never"], "description": "allowed lets the person's settings pick your recommended choice when they do not answer in time; only when that choice's undo is easy. Leave it out, or never, for anything destructive, paid, or that leaves the machine."},
        },
        "required": ["question", "choices", "recommended", "reason"],
        "additionalProperties": false,
    })
}

/// `ask_owner`'s input read as the Decision it keeps, under a key new to
/// it, and refused with the code `ask_owner` refuses it with. The time is
/// the service's to stamp when it keeps it.
///
/// # Errors
/// `invalid_request` for input off the schema; an ask refusal's code.
pub fn owner_ask(arguments: Value) -> Result<OwnerAsk, String> {
    parse::<Ask>(arguments)?.kept()
}

/// Published input schemas are objects; serde would also decode a struct from an array.
pub(crate) fn parse<T: serde::de::DeserializeOwned>(arguments: Value) -> Result<T, String> {
    if !arguments.is_object() {
        return Err("invalid_request".into());
    }
    serde_json::from_value(arguments).map_err(|_| "invalid_request".into())
}
