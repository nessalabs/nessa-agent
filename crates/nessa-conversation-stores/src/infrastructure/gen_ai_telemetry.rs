use crate::for_stores::{at, turn_span};
use nessa_agent_ports::{
    agent_execution::traces::{AttributeValue, GenAiSpan, SpanExporter},
    clock::{Clock, ClockInstant},
};
use nessa_telemetry::{Event, SpanRef, Telemetry};
use std::sync::Arc;

const CONTENT: [&str; 4] = [
    "gen_ai.input.messages",
    "gen_ai.output.messages",
    "gen_ai.tool.call.arguments",
    "gen_ai.tool.call.result",
];
const CONVERSATION: &str = "gen_ai.conversation.id";
const EXECUTION: &str = "nessa.execution.id";

pub struct GenAiTelemetry {
    telemetry: Telemetry,
    clock: Arc<dyn Clock>,
}

impl GenAiTelemetry {
    pub fn new(telemetry: Telemetry, clock: Arc<dyn Clock>) -> Self {
        Self { telemetry, clock }
    }

    fn event(&self, span: &GenAiSpan) -> Event {
        let wall = |elapsed| at(self.clock.unix_ms_at(ClockInstant::from_origin(elapsed)));
        let turn = match (span.string(CONVERSATION), span.string(EXECUTION)) {
            (Some(conversation), Some(execution)) => Some(turn_span(conversation, execution)),
            _ => None,
        };
        let trace = turn.as_ref().map_or_else(
            || format!("gen_ai/{}", span.trace_id()),
            |turn| turn.trace().to_owned(),
        );
        let own = |id: &str| SpanRef::new(trace.clone(), format!("gen_ai/{id}"));
        let mut event = Event::span(
            span.name().to_owned(),
            own(span.span_id()),
            wall(span.start()),
            wall(span.end()),
        );
        match (span.parent_span_id(), turn) {
            (Some(parent), _) => event = event.parent(own(parent)),
            (None, Some(turn)) => event = event.parent(turn),
            (None, None) => {}
        }
        for (key, value) in span.attributes() {
            if CONTENT.contains(&key.as_str()) {
                continue;
            }
            event = match value {
                AttributeValue::String(text) => event.attr(key.clone(), text.clone()),
                AttributeValue::Int(number) => event.attr(key.clone(), *number),
                AttributeValue::Bool(flag) => event.attr(key.clone(), *flag),
                AttributeValue::Strings(texts) => event.attr(key.clone(), texts.join(",")),
            };
        }
        event
    }
}

impl SpanExporter for GenAiTelemetry {
    fn export(&self, span: &GenAiSpan) {
        self.telemetry.emit_with(|| self.event(span));
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/gen_ai_telemetry.rs"]
mod tests;
