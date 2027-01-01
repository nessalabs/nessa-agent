use super::owner_ask::supplied;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_agent_domain::agent_execution::sessions::{ViewBody, ViewRecord};
use nessa_conversation::application::{
    AgentToolRequest, ConversationService, ViewWrite, ViewWriteError,
};
use nessa_conversation_core::ConversationId;
use nessa_github::domain::GithubRepository;
use nessa_session_view::agent_view::{
    self, FigureFacts, PageHeight, ViewContent, ViewKind, ViewRefusal, CANCEL_MESSAGE, FIGURE_TOOL,
    MAX_FIGURE_LINE_CHARS, MAX_FIGURE_VALUE_CHARS, MAX_PAGE_BYTES, MAX_PULL_NUMBER,
    MAX_REPOSITORY_CHARS, MAX_TIMER_LABEL_CHARS, MAX_TIMER_SECONDS, MAX_VIEW_ACTIONS,
    MAX_VIEW_ANSWER_CHARS, MAX_VIEW_FALLBACK_CHARS, MAX_VIEW_LABEL_CHARS, MAX_VIEW_LINE_CHARS,
    MAX_VIEW_PLACE_CHARS, MAX_VIEW_TEXT_CHARS, TIMER_TOOL, VIEW_TOOL,
};
use nessa_session_view::flight::{FlightStatus, AIRPORT_PATTERN, MAX_FLIGHT_WORD_CHARS};
use nessa_session_view::place_time::PLACE_TIME_PATTERN;
use nessa_session_view::weather::{
    Sky, TemperatureUnit, MAX_WEATHER_HOURS, MIN_WEATHER_HOURS, MOST_DEGREES, PLACE_HOUR_PATTERN,
};
use nessa_types::view_action::VIEW_ACTION_ID_PATTERN;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tokio::sync::watch;

const OWN_BUTTONS: &str =
    "view_action: a message card has Send and Cancel by itself, so leave actions out";
const KINDS: [ViewKind; 5] = [
    ViewKind::Message,
    ViewKind::Page,
    ViewKind::Checks,
    ViewKind::Weather,
    ViewKind::Flight,
];
const PLACE_TIME: &str = "on the clock there, with its offset: 2026-12-30T17:00:00-08:00";
const PAGE_WIDTH: &str = "about 360 pixels";

pub(super) fn is_view_tool(tool: &str) -> bool {
    [VIEW_TOOL, TIMER_TOOL, FIGURE_TOOL].contains(&tool)
}

pub(super) fn definitions() -> [Value; 3] {
    [definition(), timer_definition(), figure_definition()]
}

fn timer_definition() -> Value {
    json!({
        "name": TIMER_TOOL,
        "description": "Set a timer the person asked for, such as \"set a timer for 1 hour\" or \"tell me when 20 minutes are up\". They see it count down in the chat and can pause it, cancel it or add time. When it ends their computer shows one notice, also if the chat is closed or Nessa was away. You are not told when it ends: when you have work to do at a later time, schedule_message wakes you. Its length is fixed once it is set. To cancel it, call show_view with end true and the viewId and revision given here as viewId and ifRevision.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "label": {"type": "string", "minLength": 1, "maxLength": MAX_TIMER_LABEL_CHARS, "description": "What it is for: Pasta, or 20 minute timer."},
                "seconds": {"type": "integer", "minimum": 1, "maximum": MAX_TIMER_SECONDS},
            },
            "required": ["label", "seconds"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
    })
}

fn figure_definition() -> Value {
    json!({
        "name": FIGURE_TOOL,
        "description": "Show the number that answers the person as a card they read at a glance: a rate, a price, a score, a total, a distance, how long something takes. It fits whenever what they asked comes down to one number, looked up or worked out, such as \"what is inflation in the US\" or \"how much did we spend in May\". When you kept a plan with update_plan for it, the plan's card turns into this number once every step is done. Then write only what the card does not say: what moved it, or what to be careful about. Several numbers to compare read better as a table in your answer. The answer gives viewId and revision: pass them back as viewId and ifRevision, with every field again, if the number changes.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "value": {"type": "string", "minLength": 1, "maxLength": MAX_FIGURE_VALUE_CHARS, "description": "The number with its unit, as people write it: 3.7%, $1,240, 42 km, 5-1."},
                "label": {"type": "string", "minLength": 1, "maxLength": MAX_FIGURE_LINE_CHARS, "description": "What the number is: US annual inflation."},
                "period": {"type": "string", "minLength": 1, "maxLength": MAX_FIGURE_LINE_CHARS, "description": "When it holds, if that matters: November 2026."},
                "source": {"type": "string", "minLength": 1, "maxLength": MAX_FIGURE_LINE_CHARS, "description": "Who says so, when you looked it up: Bureau of Labor Statistics."},
                "viewId": {"type": "string", "description": "The number to change. Leave it out to show a new one."},
                "ifRevision": {"type": "integer", "minimum": 1, "description": "The revision you were last given for viewId."},
            },
            "required": ["value", "label"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
    })
}

fn definition() -> Value {
    let kinds = KINDS.map(ViewKind::name);
    let airport = json!({
        "type": "object",
        "properties": {
            "code": {"type": "string", "pattern": AIRPORT_PATTERN, "description": "YVR."},
            "city": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_PLACE_CHARS},
        },
        "required": ["code", "city"],
        "additionalProperties": false,
    });
    json!({
        "name": VIEW_TOOL,
        "description": format!("Show the person a small card in the chat that they can read at a glance and answer with one press. Use it only when they will look at it again or press it; say everything else in words. message: a message you wrote for somebody, for the person to approve before it is sent. Show it instead of pasting the message, and do not send the message yourself until the button for it is pressed. They can change its words in the card first: the press then brings their exact words, and those are what you send. The card has two buttons of its own, Send and Cancel, so leave actions out. The person tells you in words when they want it written another way. Offer to send only when you have a tool that really sends there; if not, say so and write the message in the chat instead. When they ask in words to send it, name the button to press. checks: a pull request on GitHub whose checks the person waits for. Name it and leave actions out: the card reads its title and its checks itself, counts them while they run and says how they ended. You are not told when they end, so to do something then, watch them yourself; do not repeat the card's news in words. It settles by itself, so end it only when the person no longer wants it. weather: how the next hours are where the person is or is going, when when matters to them: pick the hours that answer them. flight: one flight they wait for or take. Look both up first with a tool of yours and leave actions out; if you cannot look it up, say so and show no card. The card works out the time left and becomes small by itself once it is over, but it knows only what you told it: change it when you learn of a delay, a gate or that it landed. page: a small page of your own, for something no other card can show: a game, a counter, a chart to play with. Publish it with publish_file first as one .html file of at most {} KB with its script and styles inside, then pass its artifactId. It is drawn {} wide on a card that is light or dark as the person's screen is, so take colours from var(--foreground), var(--muted-foreground) and var(--border), never from prefers-color-scheme, and leave the background alone. It reaches no network, keeps nothing and cannot send you anything, so put what the person should tell you in actions. To change it, publish it again and change the view. Ask a question with choices with ask_owner and show steps with update_plan, never here. actions are the buttons: when one is pressed, its answer comes back to you as the person's next message, naming the view, so end your turn after showing a view that waits for one. A press starts nothing else: it cannot run a tool or allow anything. fallback says in one sentence what the card shows, for a place that cannot draw it. The answer gives the buttons a message has, so speak only of those, and viewId and revision: pass them back as viewId and ifRevision to change the card, or with end true once it is settled, such as a message that was sent or cancelled, which leaves it as a small finished card. view_changed:N means the revision you hold is old and the card is at N. view_being_sent means the person just pressed the button that sends, so leave the card alone: their answer is their next message. At most {} cards in one turn (view_limit_reached).", MAX_PAGE_BYTES / 1024, PAGE_WIDTH, ViewRecord::MAX_PER_TURN),
        "inputSchema": {
            "type": "object",
            "properties": {
                "viewId": {"type": "string", "description": "The view to change or end. Leave it out to show a new one."},
                "ifRevision": {"type": "integer", "minimum": 1, "description": "The revision you were last given for viewId."},
                "end": {"type": "boolean", "description": "End the view viewId names. Send no other field with it."},
                "kind": {"type": "string", "enum": kinds},
                "message": {
                    "type": "object",
                    "description": "For kind message.",
                    "properties": {
                        "to": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "Who it is for, and where if that is not clear: Mia, or #launch in Slack."},
                        "address": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "The number or email address it goes to, exactly as a tool or the person gave it. The card shows it with the name and picture their Contacts have for it. Leave it out rather than guess."},
                        "subject": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "For an email."},
                        "text": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_TEXT_CHARS, "description": "The message exactly as it will be sent."},
                        "sends": {"type": "boolean", "description": "True when Send should send it as a text from the person's own Mac. It needs an address, an email address or a whole number such as +16045550142, and no subject. Nessa then sends exactly the words the card shows, and you hear \"Sent.\" only once they went out. You need no other way to send it. Without it Send only tells you to send it."},
                    },
                    "required": ["to", "text"],
                    "additionalProperties": false,
                },
                "page": {
                    "type": "object",
                    "description": "For kind page.",
                    "properties": {
                        "artifactId": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LINE_CHARS, "description": "What publish_file gave you for the .html file."},
                        "title": {"type": "string", "minLength": 1, "maxLength": MAX_TIMER_LABEL_CHARS, "description": "What it is: Tempo tapper."},
                        "height": {"type": "string", "enum": PageHeight::ALL, "description": "short is 160 pixels, medium 260, tall 400."},
                    },
                    "required": ["artifactId", "title", "height"],
                    "additionalProperties": false,
                },
                "checks": {
                    "type": "object",
                    "description": "For kind checks.",
                    "properties": {
                        "repository": {"type": "string", "minLength": 3, "maxLength": MAX_REPOSITORY_CHARS, "description": "owner/name on github.com."},
                        "number": {"type": "integer", "minimum": 1, "maximum": MAX_PULL_NUMBER, "description": "The pull request's number."},
                    },
                    "required": ["repository", "number"],
                    "additionalProperties": false,
                },
                "weather": {
                    "type": "object",
                    "description": "For kind weather.",
                    "properties": {
                        "place": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_PLACE_CHARS, "description": "Vancouver."},
                        "unit": {"type": "string", "enum": TemperatureUnit::ALL, "description": "What people there use."},
                        "hours": {
                            "type": "array",
                            "minItems": MIN_WEATHER_HOURS,
                            "maxItems": MAX_WEATHER_HOURS,
                            "description": "In order of time.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "at": {"type": "string", "pattern": PLACE_HOUR_PATTERN, "description": format!("A whole hour, {PLACE_TIME}.")},
                                    "temperature": {"type": "integer", "minimum": -MOST_DEGREES, "maximum": MOST_DEGREES},
                                    "sky": {"type": "string", "enum": Sky::ALL},
                                },
                                "required": ["at", "temperature", "sky"],
                                "additionalProperties": false,
                            },
                        },
                    },
                    "required": ["place", "unit", "hours"],
                    "additionalProperties": false,
                },
                "flight": {
                    "type": "object",
                    "description": "For kind flight.",
                    "properties": {
                        "who": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_PLACE_CHARS, "description": "Who is on it: Maya. Leave it out when it is the person."},
                        "number": {"type": "string", "minLength": 1, "maxLength": MAX_FLIGHT_WORD_CHARS, "description": "AC 121."},
                        "from": airport,
                        "to": airport,
                        "departs": {"type": "string", "pattern": PLACE_TIME_PATTERN, "description": format!("The latest time it is expected to leave, {PLACE_TIME}.")},
                        "lands": {"type": "string", "pattern": PLACE_TIME_PATTERN, "description": format!("The latest time it is expected to land, {PLACE_TIME}.")},
                        "gate": {"type": "string", "minLength": 1, "maxLength": MAX_FLIGHT_WORD_CHARS, "description": "The gate they need: where it leaves if they are on it, where it lands if they meet somebody. B22."},
                        "status": {"type": "string", "enum": FlightStatus::ALL, "description": "landed only when it was reported to have landed."},
                    },
                    "required": ["number", "from", "to", "departs", "lands", "status"],
                    "additionalProperties": false,
                },
                "actions": {
                    "type": "array",
                    "maxItems": MAX_VIEW_ACTIONS,
                    "description": "The buttons of a page. The first is the main button.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": {"type": "string", "pattern": VIEW_ACTION_ID_PATTERN},
                            "label": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_LABEL_CHARS, "description": "One or two words."},
                            "answer": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_ANSWER_CHARS, "description": "What the person says to you by pressing it, one line."},
                        },
                        "required": ["id", "label", "answer"],
                        "additionalProperties": false,
                    },
                },
                "fallback": {"type": "string", "minLength": 1, "maxLength": MAX_VIEW_FALLBACK_CHARS},
            },
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Target {
    #[serde(default, deserialize_with = "supplied")]
    view_id: Option<String>,
    #[serde(default, deserialize_with = "supplied")]
    if_revision: Option<u32>,
    #[serde(default)]
    end: bool,
}

fn is_on_github(repository: &str) -> bool {
    repository
        .split_once('/')
        .is_some_and(|(owner, name)| GithubRepository::new(owner, name).is_ok())
}

fn refused() -> String {
    "invalid_request".to_owned()
}

impl Target {
    fn taken_from(fields: &mut Map<String, Value>, names: &[&str]) -> Result<Self, String> {
        let named: Map<_, _> = names
            .iter()
            .filter_map(|name| fields.remove_entry(*name))
            .collect();
        serde_json::from_value(Value::Object(named)).map_err(|_| refused())
    }

    fn view(self) -> Result<Option<(ViewId, u32)>, String> {
        match (self.view_id, self.if_revision) {
            (None, None) if !self.end => Ok(None),
            (Some(view), Some(if_revision)) => ViewId::read(&view)
                .map(|view| Some((view, if_revision)))
                .ok_or_else(|| "view_not_found".to_owned()),
            _ => Err(refused()),
        }
    }
}

fn written(view: Option<(ViewId, u32)>, content: &ViewContent) -> Result<ViewWrite, String> {
    let encoded = serde_json::to_string(content).map_err(|_| refused())?;
    let body = ViewBody::new(encoded).map_err(|_| "view_too_long".to_owned())?;
    Ok(match view {
        Some((view, if_revision)) => ViewWrite::Change {
            view,
            if_revision,
            body,
        },
        None => ViewWrite::Show(body),
    })
}

fn give_buttons(fields: &mut Map<String, Value>) -> Result<(), String> {
    if fields.contains_key("actions") {
        return Err(OWN_BUTTONS.to_owned());
    }
    let sends = match fields
        .get_mut("message")
        .and_then(Value::as_object_mut)
        .and_then(|message| message.remove("sends"))
    {
        None => false,
        Some(Value::Bool(sends)) => sends,
        Some(_) => return Err(refused()),
    };
    let answer = if sends { "Sent." } else { "Send it." };
    fields.insert(
        "actions".to_owned(),
        json!([
            {"id": "send", "label": "Send", "answer": answer, "sends": sends},
            {"id": CANCEL_MESSAGE, "label": "Cancel", "answer": "Don't send it."},
        ]),
    );
    Ok(())
}

pub(super) fn checked(arguments: Value) -> Result<ViewWrite, String> {
    let Value::Object(mut fields) = arguments else {
        return Err(refused());
    };
    let target = Target::taken_from(&mut fields, &["viewId", "ifRevision", "end"])?;
    let end = target.end;
    let view = target.view()?;
    if let (Some((view, if_revision)), true) = (view, end) {
        return fields
            .is_empty()
            .then_some(ViewWrite::End { view, if_revision })
            .ok_or_else(refused);
    }
    if fields.get("kind") == Some(&json!(ViewKind::Message.name())) {
        give_buttons(&mut fields)?;
    }
    let content = agent_view::checked(Value::Object(fields)).map_err(|error| error.code())?;
    if content
        .page
        .as_ref()
        .is_some_and(|page| page.file.is_some())
    {
        return Err(refused());
    }
    if content
        .checks
        .as_ref()
        .is_some_and(|pull| !is_on_github(&pull.repository))
    {
        return Err(ViewRefusal::Text.code().to_owned());
    }
    if !KINDS.contains(&content.kind) {
        return Err(ViewRefusal::Kind.code().to_owned());
    }
    written(view, &content)
}

pub(super) fn figure_checked(arguments: Value) -> Result<ViewWrite, String> {
    let Value::Object(mut fields) = arguments else {
        return Err(refused());
    };
    let view = Target::taken_from(&mut fields, &["viewId", "ifRevision"])?.view()?;
    let facts: FigureFacts =
        serde_json::from_value(Value::Object(fields)).map_err(|_| refused())?;
    let kind = ViewKind::Figure.name();
    let figure = json!({"kind": kind, "figure": facts, "fallback": facts.in_words()});
    let content = agent_view::checked(figure).map_err(|error| error.code())?;
    written(view, &content)
}

pub(super) fn timer_checked(arguments: Value) -> Result<ViewWrite, String> {
    if !arguments.is_object() {
        return Err(refused());
    }
    let label = arguments.get("label").and_then(Value::as_str);
    let label = label.unwrap_or_default().trim();
    let fallback = format!("A timer is running: {label}");
    let timer = json!({"kind": ViewKind::Timer.name(), "timer": arguments, "fallback": fallback});
    let content = agent_view::checked(timer).map_err(|error| error.code())?;
    written(None, &content)
}

pub(super) async fn run(
    service: ConversationService,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, String> {
    let write = match tool.as_str() {
        TIMER_TOOL => timer_checked(arguments)?,
        FIGURE_TOOL => figure_checked(arguments)?,
        _ => checked(arguments)?,
    };
    let ends = matches!(write, ViewWrite::End { .. });
    let command = super::conversation_tools::identity(&source, &call, &tool);
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            tool,
            None,
            AgentToolRequest {
                logical: call.clone(),
                command,
            },
            stop,
        )
        .await
        .map_err(super::conversation_tools::code)?;
    let record = service
        .agent_record_view(&admitted, &call, write)
        .await
        .map_err(|error| match error {
            ViewWriteError::Changed(revision) => format!("view_changed:{revision}"),
            error => error.code().to_owned(),
        })?;
    Ok(answer(&record, ends))
}

fn answer(record: &ViewRecord, ends: bool) -> Value {
    let ended = ends || record.ended;
    let mut answer = json!({
        "viewId": record.view.to_string(),
        "revision": record.revision,
        "state": if ended { "ended" } else { "shown" },
    });
    let shown = serde_json::from_str::<ViewContent>(record.body.as_str());
    if let (
        false,
        Ok(ViewContent {
            kind: ViewKind::Message,
            actions,
            ..
        }),
    ) = (ended, shown)
    {
        let labels: Vec<_> = actions.into_iter().map(|action| action.label).collect();
        answer["buttons"] = json!(labels);
    }
    answer
}

#[cfg(test)]
#[path = "../tests/conversation/view_tool.rs"]
mod tests;
