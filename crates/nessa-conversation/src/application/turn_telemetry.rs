use super::{SentFrom, TurnOrigin};
use nessa_telemetry::{Event, SpanRef};
use std::time::{Duration, SystemTime};

pub const TURN_SPAN: &str = "nessa.turn";

pub fn at(unix_ms: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(unix_ms)
}

pub fn turn_span(conversation: &str, execution: &str) -> SpanRef {
    SpanRef::new(format!("{conversation}/{execution}"), "turn")
}

pub fn turn_submitted(
    conversation: &str,
    execution: &str,
    origin: Option<&TurnOrigin>,
    sent_from: Option<&SentFrom>,
    unix_ms: u64,
) -> Event {
    let mut event = Event::span_start(TURN_SPAN, turn_span(conversation, execution), at(unix_ms))
        .attr("nessa.conversation.id", conversation.to_owned())
        .attr("nessa.turn.execution_id", execution.to_owned())
        .attr(
            "nessa.origin.kind",
            origin.map_or("unread", TurnOrigin::kind),
        );
    if let Some(origin) = origin {
        event = match origin {
            TurnOrigin::Person { device } => event.attr("nessa.origin.device", device.name()),
            TurnOrigin::Grant { grant, device } => event
                .attr("nessa.origin.grant", grant.clone())
                .attr("nessa.origin.device", device.name()),
            TurnOrigin::Agent { thread, execution } => event.link(turn_span(thread, execution)),
            TurnOrigin::Resumed { execution }
            | TurnOrigin::Continued { execution }
            | TurnOrigin::Nudge { execution } => event.link(turn_span(conversation, execution)),
            TurnOrigin::Event { source } => event.attr("nessa.origin.event_source", source.clone()),
            TurnOrigin::Workflow { workflow } => {
                event.attr("nessa.origin.workflow", workflow.clone())
            }
            TurnOrigin::App { server, tool } => event
                .attr("nessa.origin.app.server", server.clone())
                .attr("nessa.origin.app.tool", tool.clone()),
            TurnOrigin::Plugin { app } => event.attr("nessa.origin.plugin", app.clone()),
            TurnOrigin::AutoPick | TurnOrigin::DecisionHelper | TurnOrigin::Internal => event,
        };
    }
    if let Some(sent) = sent_from {
        event = event
            .attr("nessa.client", sent.client.clone())
            .attr("nessa.spoken", sent.spoken);
    }
    event
}

pub fn turn_refused(conversation: &str, execution: &str, unix_ms: u64) -> Event {
    Event::span_end(TURN_SPAN, turn_span(conversation, execution), at(unix_ms))
        .attr("nessa.turn.outcome", "refused")
}

pub fn turn_point(conversation: &str, execution: &str, name: &'static str, unix_ms: u64) -> Event {
    Event::point(name, at(unix_ms)).within(turn_span(conversation, execution))
}

pub fn turn_ended(
    conversation: &str,
    execution: &str,
    stage: &'static str,
    cause: &'static str,
    unix_ms: u64,
) -> Event {
    Event::span_end(TURN_SPAN, turn_span(conversation, execution), at(unix_ms))
        .attr("nessa.turn.outcome", stage)
        .attr("nessa.turn.cause", cause)
}

pub fn turn_resumed(
    conversation: &str,
    source: &str,
    successor: &str,
    cause: &'static str,
    unix_ms: u64,
) -> Event {
    Event::span_start(TURN_SPAN, turn_span(conversation, successor), at(unix_ms))
        .link(turn_span(conversation, source))
        .attr("nessa.conversation.id", conversation.to_owned())
        .attr("nessa.turn.execution_id", successor.to_owned())
        .attr("nessa.origin.kind", "resumed")
        .attr("nessa.turn.resumed_after", cause)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::Device;
    use nessa_telemetry::{Shape, Value};

    fn attribute<'a>(event: &'a Event, key: &str) -> Option<&'a Value> {
        event
            .attributes()
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    #[test]
    fn a_submitted_turn_says_its_origin_and_links_the_turn_it_came_from() {
        let relayed = turn_submitted(
            "c",
            "7",
            Some(&TurnOrigin::Agent {
                thread: "p".into(),
                execution: "3".into(),
            }),
            None,
            1_000,
        );
        assert_eq!(
            relayed.shape(),
            &Shape::SpanStart {
                span: turn_span("c", "7"),
                parent: None,
                links: vec![turn_span("p", "3")],
            }
        );
        assert_eq!(
            attribute(&relayed, "nessa.origin.kind"),
            Some(&"agent".into())
        );
        assert_eq!(relayed.at(), at(1_000));

        let spoken = turn_submitted(
            "c",
            "8",
            Some(&TurnOrigin::Person {
                device: Device::Computer,
            }),
            Some(&SentFrom {
                client: "nessa-browser".into(),
                spoken: true,
            }),
            0,
        );
        assert_eq!(
            attribute(&spoken, "nessa.origin.device"),
            Some(&"computer".into())
        );
        assert_eq!(
            attribute(&spoken, "nessa.client"),
            Some(&"nessa-browser".into())
        );
        assert_eq!(attribute(&spoken, "nessa.spoken"), Some(&true.into()));

        let unread = turn_submitted("c", "9", None, None, 0);
        assert_eq!(
            attribute(&unread, "nessa.origin.kind"),
            Some(&"unread".into())
        );
    }

    #[test]
    fn a_resumed_turn_starts_its_own_span_linked_to_the_one_it_continues() {
        let event = turn_resumed("c", "1", "1-r1", "interrupted", 5);
        let Shape::SpanStart { span, links, .. } = event.shape() else {
            panic!("a successor starts a span")
        };
        assert_eq!(span, &turn_span("c", "1-r1"));
        assert_eq!(links, &vec![turn_span("c", "1")]);
    }
}
