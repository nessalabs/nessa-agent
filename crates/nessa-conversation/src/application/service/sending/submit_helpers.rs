use super::super::super::Writer;
use super::super::turn_origins::{owner_wrote, TurnOrigin};
use nessa_agent_domain::agent_execution::executions::{Initiation, Initiator};
use nessa_agent_domain::agent_execution::permissions::TurnStanding;

pub(in crate::application::service) fn turn_standing(
    writer: &Writer,
    initiation: &Initiation,
    sent_by: Option<&TurnOrigin>,
) -> TurnStanding {
    let wrote = sent_by.is_some_and(|origin| owner_wrote(initiation.initiator(), origin));
    if !writer.offers_remember() || !matches!(initiation.initiator(), Initiator::Owner) {
        TurnStanding::Other
    } else if wrote || matches!(writer, Writer::Pressed(..)) {
        TurnStanding::OwnerPresent
    } else {
        TurnStanding::OwnerAway
    }
}
