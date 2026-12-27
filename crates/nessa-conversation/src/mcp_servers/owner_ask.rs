use nessa_session_view::view::{
    AskAssumption, AskEffort, AskPick, AskUndo, AssumptionBasis, AutoPick, OwnerAsk,
    OwnerAskChoice, OwnerAskKind, MAX_ASK_ASSUMPTIONS, MAX_ASK_BACKGROUND_BYTES, MAX_ASK_CHOICES,
    MAX_ASK_CHOICE_DETAIL_BYTES, MAX_ASK_DETAILS, MAX_ASK_DETAIL_BYTES, MAX_ASK_LABEL_BYTES,
    MAX_ASK_LINE_BYTES, MAX_ASK_QUESTION_BYTES, MAX_ASK_STEPS, MAX_ASK_STEP_BYTES, MIN_ASK_CHOICES,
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
pub(crate) fn word<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let word = String::deserialize(deserializer)?;
    serde_json::from_value(Value::String(word)).map_err(serde::de::Error::custom)
}
pub(crate) fn supplied_word<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    word(deserializer).map(Some)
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
struct RuleRef {
    id: String,
    rev: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum AssumptionBasisWord {
    Guess,
    Fact,
    Rule,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Assumption {
    text: String,
    #[serde(deserialize_with = "word")]
    basis: AssumptionBasisWord,
    #[serde(default, deserialize_with = "supplied")]
    rule: Option<RuleRef>,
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
    #[serde(default, deserialize_with = "supplied_word")]
    picks: Option<AskPick>,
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
                    picks: choice.picks,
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
                .map(|assumption| {
                    let basis = match (assumption.basis, assumption.rule) {
                        (AssumptionBasisWord::Guess, None) => AssumptionBasis::Guess,
                        (AssumptionBasisWord::Fact, None) => AssumptionBasis::Fact,
                        (AssumptionBasisWord::Rule, Some(rule))
                            if !rule.id.trim().is_empty() && rule.rev >= 1 =>
                        {
                            AssumptionBasis::Rule {
                                id: rule.id.trim().to_owned(),
                                rev: rule.rev,
                            }
                        }
                        _ => return Err("invalid_request".to_owned()),
                    };
                    Ok(AskAssumption {
                        text: assumption.text.trim().to_owned(),
                        basis,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
            asked_of: None,
            kind: OwnerAskKind::Decision,
            screening_deadline_ms: None,
            stakes: None,
            why_you: None,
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
                        "picks": {"type": "string", "enum": ["folder"], "description": "Optional. folder makes this choice open a folder window for the person, laid out like Finder, instead of making them type a path: use it when you need to know where something is or should go. Their answer is the label, then the folder's path and the computer it is on. It gives you no access to that folder. Anything else that could answer, such as a link, is a choice of its own or their own words. An answer with the label alone means they had no folder window: ask for the path."},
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
            "assumptions": {
                "type": "array",
                "maxItems": MAX_ASK_ASSUMPTIONS,
                "items": {
                    "type": "object",
                    "properties": {
                        "text": {"type": "string", "minLength": 1, "maxLength": MAX_ASK_LINE_BYTES, "description": "One thing you took for granted in asking, in one line, such as \"Webhooks are on for this repo\"."},
                        "basis": {"type": "string", "enum": ["guess", "fact", "rule"], "description": "guess when you supposed it; fact when you found it (a file, a setting, a log); rule when it rests on a confirmed project rule."},
                        "rule": {
                            "type": "object",
                            "properties": {
                                "id": {"type": "string", "minLength": 1, "maxLength": nessa_conversation_core::project_rules::MAX_RULE_ID_BYTES},
                                "rev": {"type": "integer", "minimum": 1}
                            },
                            "required": ["id", "rev"],
                            "additionalProperties": false,
                            "description": "Required when basis is rule: the confirmed project rule id and its exact current rev from project_rules or turn context. Omit for guess or fact."
                        }
                    },
                    "required": ["text", "basis"],
                    "additionalProperties": false
                },
                "description": "Optional. What the question rests on that the person may know better. Each is shown with Not true, which sends the question back to you with their correction instead of an answer."
            },
            "autoPick": {"type": "string", "enum": ["allowed", "never"], "description": "allowed lets the person's settings pick your recommended choice when they do not answer in time; only when that choice's undo is easy and it picks nothing. Leave it out, or never, for anything destructive, paid, or that leaves the machine."},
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
