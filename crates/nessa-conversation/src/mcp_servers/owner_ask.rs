use nessa_protocol::conversation::view::{
    AskAssumption, AskEffort, AskUndo, AssumptionBasis, AutoPick, OwnerAsk, OwnerAskChoice,
    MAX_ASK_ASSUMPTIONS, MAX_ASK_BACKGROUND_BYTES, MAX_ASK_CHOICES, MAX_ASK_CHOICE_DETAIL_BYTES,
    MAX_ASK_DETAILS, MAX_ASK_DETAIL_BYTES, MAX_ASK_LABEL_BYTES, MAX_ASK_LINE_BYTES,
    MAX_ASK_QUESTION_BYTES, MAX_ASK_STEPS, MAX_ASK_STEP_BYTES, MIN_ASK_CHOICES,
};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};

pub(crate) fn supplied<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}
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
    #[serde(default, deserialize_with = "supplied")]
    background: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    steps: Option<Vec<String>>,
    #[serde(default, deserialize_with = "supplied")]
    assumptions: Option<Vec<Assumption>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Assumption {
    text: String,
    #[serde(deserialize_with = "word")]
    basis: AssumptionBasis,
}
fn word<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let word = String::deserialize(deserializer)?;
    serde_json::from_value(Value::String(word)).map_err(serde::de::Error::custom)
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
    #[serde(default, deserialize_with = "supplied")]
    detail: Option<String>,
}
impl Ask {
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
                    detail: choice.detail.map(|detail| detail.trim().to_owned()),
                })
                .collect(),
            recommended: self.recommended,
            reason: self.reason.trim().to_owned(),
            asked_at_ms: 0,
            shown_at_ms: None,
            call_pause_ended_at_ms: None,
            access: None,
            summary: self.summary.map(|summary| summary.trim().to_owned()),
            auto_pick: self.auto_pick,
            background: self
                .background
                .map(|background| background.trim().to_owned()),
            steps: trimmed(self.steps),
            assumptions: self
                .assumptions
                .unwrap_or_default()
                .into_iter()
                .map(|assumption| AskAssumption {
                    text: assumption.text.trim().to_owned(),
                    basis: assumption.basis,
                })
                .collect(),
            asked_of: None,
        };
        ask.check().map_err(|refusal| refusal.code().to_owned())?;
        Ok(ask)
    }
}
fn trimmed(lines: Option<Vec<String>>) -> Vec<String> {
    lines
        .unwrap_or_default()
        .into_iter()
        .map(|line| line.trim().to_owned())
        .collect()
}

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
                        "detail": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_CHOICE_DETAIL_BYTES, "description": "Optional. This option written out in Markdown for a decision that needs it: what it changes and how, a ```mermaid sequence diagram or chart when the flow matters, and why or why not. The person reads it as a section of a short design document; leave it out for a quick choice."},
                    },
                    "required": ["label", "consequence"],
                    "additionalProperties": false,
                },
            },
            "recommended": {"type": "integer", "minimum": 0, "maximum": MAX_ASK_CHOICES - 1, "description": "Index into choices of the one you recommend."},
            "reason": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "Why you recommend it, in one line."},
            "summary": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "One line under the question: what it is about, readable without the chat above."},
            "background": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_BACKGROUND_BYTES, "description": "Optional. What the person needs to decide well when it is not obvious, in Markdown: what you found, the evidence (a log line, a table, the files involved), and what each choice would really change. Shown as the Context section of the decision page, where ```mermaid diagrams and charts get room; leave it out for a quick choice."},
            "steps": {"type": "array", "maxItems": MAX_ASK_STEPS, "items": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_STEP_BYTES}, "description": "Optional. What you did to get to this question, one short line each, in order."},
            "assumptions": {"type": "array", "maxItems": MAX_ASK_ASSUMPTIONS, "items": {"type": "object", "properties": {"text": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "One thing you took for granted in asking, in one line, such as \"Webhooks are on for this repo\"."}, "basis": {"type": "string", "enum": ["guess", "fact"], "description": "guess when you supposed it; fact when you found it (a file, a setting, a log)."}}, "required": ["text", "basis"], "additionalProperties": false}, "description": "Optional. What the question rests on that the person may know better. Each is shown with Not true, which sends the question back to you with their correction instead of an answer."},
            "autoPick": {"type": "string", "enum": ["allowed", "never"], "description": "allowed lets the person's settings pick your recommended choice when they do not answer in time; only when that choice's undo is easy. Leave it out, or never, for anything destructive, paid, or that leaves the machine."},
        },
        "required": ["question", "choices", "recommended", "reason"],
        "additionalProperties": false,
    })
}

pub fn owner_ask(arguments: Value) -> Result<OwnerAsk, String> {
    parse::<Ask>(arguments)?.kept()
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(arguments: Value) -> Result<T, String> {
    if !arguments.is_object() {
        return Err("invalid_request".into());
    }
    serde_json::from_value(arguments).map_err(|_| "invalid_request".into())
}
