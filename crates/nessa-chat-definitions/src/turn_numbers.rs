use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use nessa_agent_ports::agent_execution::traces::{GenAiSpan, SpanExporter, SpanStatus};
use nessa_agent_ports::clock::{Clock, ClockInstant};
use nessa_conversation::application::SavedStart;
use nessa_definitions::application::{Definitions, Outcome, Turn, Used};
use nessa_definitions::domain::Owner;
use tokio::sync::mpsc;

use crate::saved_starts::{exact, owner_of};

const WAITING_TURNS: usize = 1024;
const MAX_OPEN_TURNS: usize = 64;
const TURN: &str = "invoke_agent";
const TOOL: &str = "execute_tool";
const CANCELLED: &str = "cancelled";
const TOOL_FAILED: &str = "tool_failed";
const DECLINED: &str = "declined";

pub struct Readers(pub Vec<Arc<dyn SpanExporter>>);

impl SpanExporter for Readers {
    fn export(&self, span: &GenAiSpan) {
        for reader in &self.0 {
            reader.export(span);
        }
    }
}

struct Ended {
    owner: Owner,
    used: Used,
    turn: Turn,
}

#[derive(Clone)]
pub struct TurnNumbers(mpsc::Sender<Ended>);

impl TurnNumbers {
    pub fn new(definitions: Arc<Definitions>) -> Self {
        let (send, mut waiting) = mpsc::channel::<Ended>(WAITING_TURNS);
        tokio::spawn(async move {
            while let Some(Ended { owner, used, turn }) = waiting.recv().await {
                if let Err(why) = definitions.ended(&owner, used, turn).await {
                    tracing::warn!(?why, "a turn of a saved agent or skill was not counted");
                }
            }
        });
        Self(send)
    }

    pub fn of_chat(&self, start: &SavedStart, clock: Arc<dyn Clock>) -> ChatNumbers {
        ChatNumbers {
            numbers: self.clone(),
            owner: owner_of(start),
            used: Used {
                agent: start.agent.as_ref().and_then(exact),
                skills: start.skills.iter().filter_map(exact).collect(),
            },
            clock,
            tools: Mutex::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Tools {
    calls: u64,
    failures: u64,
    denials: u64,
}

pub struct ChatNumbers {
    numbers: TurnNumbers,
    owner: Owner,
    used: Used,
    clock: Arc<dyn Clock>,
    tools: Mutex<HashMap<String, Tools>>,
}

fn denied(span: &GenAiSpan) -> bool {
    span.string("nessa.permission.effect") == Some("deny")
        || span.string("nessa.permission.state") == Some(DECLINED)
}

fn outcome(status: &SpanStatus) -> (Outcome, Option<String>) {
    match status {
        SpanStatus::Ok => (Outcome::Finished, None),
        SpanStatus::Error { error_type } if error_type == CANCELLED => (Outcome::Stopped, None),
        SpanStatus::Error { error_type } => (Outcome::Failed, Some(error_type.clone())),
    }
}

impl ChatNumbers {
    fn tool(&self, span: &GenAiSpan) {
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        if tools.len() >= MAX_OPEN_TURNS && !tools.contains_key(span.trace_id()) {
            tools.clear();
        }
        let told = tools.entry(span.trace_id().to_owned()).or_default();
        told.calls += 1;
        if denied(span) {
            told.denials += 1;
        } else if matches!(span.status(), SpanStatus::Error { error_type } if error_type == TOOL_FAILED)
        {
            told.failures += 1;
        }
    }

    fn turn(&self, span: &GenAiSpan) -> Option<Turn> {
        let mut tools = self.tools.lock().unwrap_or_else(PoisonError::into_inner);
        let tools = tools.remove(span.trace_id()).unwrap_or_default();
        let ended = ClockInstant::from_origin(span.end());
        let took = span.end().saturating_sub(span.start()).as_millis();
        let tokens = |key| span.int(key).and_then(|count| u64::try_from(count).ok());
        let (outcome, error) = outcome(span.status());
        Some(Turn {
            chat: span.string("gen_ai.conversation.id")?.to_owned(),
            turn: span.string("nessa.execution.id")?.to_owned(),
            ended_at_ms: self.clock.unix_ms_at(ended),
            duration_ms: u64::try_from(took).unwrap_or(u64::MAX),
            outcome,
            error,
            model: span.string("gen_ai.request.model").map(str::to_owned),
            input_tokens: tokens("gen_ai.usage.input_tokens"),
            output_tokens: tokens("gen_ai.usage.output_tokens"),
            tool_calls: tools.calls,
            tool_failures: tools.failures,
            tool_denials: tools.denials,
        })
    }
}

impl SpanExporter for ChatNumbers {
    fn export(&self, span: &GenAiSpan) {
        match span.operation() {
            TOOL => self.tool(span),
            TURN => {
                let Some(turn) = self.turn(span) else { return };
                let ended = Ended {
                    owner: self.owner.clone(),
                    used: self.used.clone(),
                    turn,
                };
                if self.numbers.0.try_send(ended).is_err() {
                    tracing::warn!("a turn of a saved agent or skill was not counted");
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/turn_numbers.rs"]
mod tests;
