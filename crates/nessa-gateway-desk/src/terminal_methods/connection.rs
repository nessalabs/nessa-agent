use std::sync::Arc;

use nessa_contract_desk::shapes::{TerminalListed, TerminalOutput};
use nessa_gateway_frame::{ConnectionGone, Event, Opened, PerConnection, Tell, UntilItEnds};

use super::shapes::summary;
use crate::terminal::{TerminalHub, TerminalLink, TerminalOwner, TerminalSignal, TerminalSignals};

pub(super) fn opened(
    hub: &Arc<TerminalHub>,
    links: &PerConnection<TerminalLink>,
    connection: Opened,
) -> UntilItEnds {
    let owner = TerminalOwner {
        organization: connection.organization.as_str().to_owned(),
        principal: connection.principal.as_str().to_owned(),
    };
    let (link, signals) = hub.connect(owner.clone(), connection.id.number());
    tokio::spawn(tell_each(signals, hub.clone(), owner, connection.tell));
    Box::new(links.keep(connection.id, link))
}

async fn tell_each(
    mut signals: TerminalSignals,
    hub: Arc<TerminalHub>,
    owner: TerminalOwner,
    tell: Arc<dyn Tell>,
) {
    while let Some(signal) = signals.recv().await {
        let Some(event) = event(signal, &hub, &owner) else {
            continue;
        };
        if let Err(ConnectionGone) = tell.tell(event).await {
            break;
        }
    }
}

fn event(signal: TerminalSignal, hub: &TerminalHub, owner: &TerminalOwner) -> Option<Event> {
    let (name, payload) = match signal {
        TerminalSignal::Output {
            terminal_id,
            view_id,
            message,
        } => (
            nessa_contract_desk::events::TERMINALS_OUTPUT_ADDED,
            serde_json::to_value(TerminalOutput {
                terminal_id,
                view_id,
                message,
            }),
        ),
        TerminalSignal::Listed => (
            nessa_contract_desk::events::TERMINALS_LIST_CHANGED,
            serde_json::to_value(TerminalListed {
                terminals: hub.list(owner).iter().map(summary).collect(),
            }),
        ),
    };
    let payload = payload.ok()?;
    Some(Event { name, payload })
}
