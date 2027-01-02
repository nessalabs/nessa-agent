use crate::projection::{hidden_input, injected_place, Projection};
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_session_view::view::{ConversationCapabilities, ConversationView};

pub fn one_turn(
    conversation_id: &str,
    snapshot: &SessionSnapshot,
    turn: &str,
) -> Option<ConversationView> {
    let record = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == turn)?;
    let person_spoke = snapshot
        .invocations
        .iter()
        .filter(|record| !hidden_input(record))
        .filter_map(|record| match injected_place(record, false)? {
            (target, offset) if target == turn => Some((offset, record)),
            _ => None,
        })
        .max_by_key(|(offset, _)| *offset);
    let mut projection = Projection::new(
        conversation_id.to_owned(),
        ConversationCapabilities::read_only(),
        None,
    );
    projection.record(record, record.result.is_none());
    if let Some((_, spoke)) = person_spoke {
        projection.record(spoke, false);
    }
    Some(projection.read())
}
