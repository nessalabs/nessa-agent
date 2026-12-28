use nessa_auth::{application::session::AppCallAsk, application::session::ScopedAppSession};
use nessa_product_values::shapes::NotAllowedDetails;
use nessa_product_values::ErrorCode;
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::OutgoingMessage;
use nessa_types::app_rights::{AppMethodRight, AppRightReach, PluginRight};

use super::{right_of, still_admits};
use crate::product::state::ProductRouteState;

const SEND: &str = "sessions.send";

fn named(method: &str, reach: AppRightReach) -> Option<PluginRight> {
    let wanted = AppMethodRight {
        reach,
        ..right_of(method)?
    };
    PluginRight::ALL
        .into_iter()
        .find(|right| right.covers() == Some(wanted))
}

fn needs<'a>(
    method: &'a str,
    reach: AppRightReach,
    asks: &[AppCallAsk],
) -> Vec<(&'a str, AppRightReach)> {
    let own_only = asks.contains(&AppCallAsk::StartLead);
    let mut needs = vec![(method, if own_only { AppRightReach::Own } else { reach })];
    for ask in asks {
        match ask {
            AppCallAsk::StartLead | AppCallAsk::StartCall | AppCallAsk::NamedChat => {
                needs.push((SEND, AppRightReach::Own));
            }
            AppCallAsk::FullAccess | AppCallAsk::StartChat => {
                needs.push((SEND, AppRightReach::Everywhere));
            }
            AppCallAsk::DecisionsCall
            | AppCallAsk::Environment
            | AppCallAsk::LinkedFiles
            | AppCallAsk::OtherChat
            | AppCallAsk::WebPage => return Vec::new(),
        }
    }
    needs
}

async fn missing(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    reach: AppRightReach,
    asks: &[AppCallAsk],
) -> Option<PluginRight> {
    for (method, reach) in needs(method, reach, asks) {
        let Some(right) = named(method, reach) else {
            continue;
        };
        if !still_admits(state, session, method, reach, &[])
            .await
            .ok()?
        {
            return Some(right);
        }
    }
    None
}

pub(super) async fn told(
    state: &ProductRouteState,
    session: &ScopedAppSession,
    method: &str,
    reach: AppRightReach,
    asks: &[AppCallAsk],
    answer: OutgoingMessage,
) -> OutgoingMessage {
    let OutgoingMessage::Response(mut frame) = answer else {
        return answer;
    };
    let Some(error) = frame
        .error
        .as_mut()
        .filter(|error| error.code == SharedRefusal::NotAllowed.code() && error.details.is_none())
    else {
        return OutgoingMessage::Response(frame);
    };
    let details = if right_of(method).is_none() {
        Some(NotAllowedDetails {
            missing: None,
            closed: Some(true),
        })
    } else {
        let missing = missing(state, session, method, reach, asks).await;
        missing.map(|right| NotAllowedDetails {
            missing: Some(right.as_str().to_owned()),
            closed: None,
        })
    };
    error.details = details.and_then(|details| serde_json::to_value(details).ok());
    OutgoingMessage::Response(frame)
}
