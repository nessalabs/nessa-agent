use crate::projection::encoded_len;
use nessa_agent_domain::agent_execution::prompts::ViewPress;
use nessa_agent_domain::agent_execution::sessions::ViewStanding;
use nessa_agent_ports::agent_execution::sessions::{InvocationRecord, SessionSnapshot};
use nessa_session_view::agent_view::{
    self, ConversationAgentView, ConversationViewPress, ViewContent, ViewKind, ViewState,
    CANCEL_MESSAGE,
};
use nessa_session_view::view::ConversationMessage;
use std::collections::{HashMap, HashSet};

const MAX_CHANGED_VIEWS: usize = 8;
const MAX_CHANGED_VIEW_BYTES: usize = 8 * 1024;

pub(crate) fn pressed(record: &InvocationRecord) -> Option<ConversationViewPress> {
    record
        .request
        .user_message
        .press()
        .map(|press| ConversationViewPress {
            view_id: press.view().to_string(),
            version: press.version().to_string(),
            action: press.action().to_owned(),
        })
}

pub fn sent_by<'a>(content: &ViewContent, last: Option<&'a ViewPress>) -> Option<&'a str> {
    last.map(ViewPress::action)
        .filter(|action| content.action(action).is_some_and(|action| action.sends))
}

fn cancelled_by<'a>(content: &ViewContent, last: Option<&'a ViewPress>) -> Option<&'a str> {
    last.map(ViewPress::action)
        .filter(|action| content.kind == ViewKind::Message && *action == CANCEL_MESSAGE)
}

pub(crate) fn turn_views(
    snapshot: &SessionSnapshot,
) -> HashMap<String, Vec<ConversationAgentView>> {
    let mut standings = snapshot.view_standings();
    let last = snapshot.last_presses();
    let mut shown: HashMap<String, Vec<ConversationAgentView>> = HashMap::new();
    for record in &snapshot.views {
        let content = serde_json::from_str(record.body.as_str())
            .ok()
            .and_then(|body| agent_view::checked(body).ok());
        let (Some(standing), Some(content)) = (standings.remove(&record.view), content) else {
            continue;
        };
        let version = standing.version().to_string();
        let press = last.get(&record.view).copied();
        let sent = sent_by(&content, press).map(str::to_owned);
        let (state, pressed) = match standing {
            ViewStanding::Open(_) if sent.is_some() => (ViewState::Answered, sent),
            ViewStanding::Open(_) => (ViewState::Open, None),
            ViewStanding::Ended(_) => (
                ViewState::Ended,
                sent.or_else(|| cancelled_by(&content, press).map(str::to_owned)),
            ),
            ViewStanding::Answered(_, turn) => (
                ViewState::Answered,
                snapshot
                    .invocations
                    .iter()
                    .find(|invocation| invocation.request.execution_id == turn)
                    .and_then(|invocation| invocation.request.user_message.press())
                    .map(|press| press.action().to_owned()),
            ),
        };
        shown
            .entry(record.turn.as_str().to_owned())
            .or_default()
            .push(ConversationAgentView {
                view_id: record.view.to_string(),
                version,
                state,
                pressed,
                words: press.and_then(ViewPress::words).map(str::to_owned),
                clock: None,
                content,
            });
    }
    shown
}

pub(crate) fn changed_views(
    snapshot: &SessionSnapshot,
    shown: &HashMap<String, Vec<ConversationAgentView>>,
) -> Vec<ConversationAgentView> {
    let places: HashMap<&str, usize> = snapshot
        .invocations
        .iter()
        .enumerate()
        .map(|(place, invocation)| (invocation.request.execution_id.as_str(), place))
        .collect();
    let mut latest: HashMap<String, usize> = snapshot
        .views
        .iter()
        .filter(|record| record.revision > 1)
        .filter_map(|record| {
            let place = places.get(record.changed_by.as_str())?;
            Some((record.view.to_string(), *place))
        })
        .collect();
    for (place, invocation) in snapshot.invocations.iter().enumerate() {
        if let Some(press) = invocation.request.user_message.press() {
            let last = latest.entry(press.view().to_string()).or_default();
            *last = place.max(*last);
        }
    }
    let mut changed: Vec<_> = shown
        .values()
        .flatten()
        .filter_map(|view| Some((*latest.get(&view.view_id)?, view)))
        .collect();
    changed.sort_by(|a, b| (b.0, &b.1.view_id).cmp(&(a.0, &a.1.view_id)));
    changed.into_iter().map(|(_, view)| view.clone()).collect()
}

pub(crate) fn unlisted<'a>(
    changed: &'a [ConversationAgentView],
    messages: &[ConversationMessage],
) -> impl Iterator<Item = &'a ConversationAgentView> {
    let listed: HashSet<String> = messages
        .iter()
        .flat_map(|message| &message.views)
        .map(|view| view.view_id.clone())
        .collect();
    changed
        .iter()
        .filter(move |view| !listed.contains(&view.view_id))
        .take(MAX_CHANGED_VIEWS)
}

pub(crate) fn room_for_changed<'a>(
    unlisted: impl Iterator<Item = &'a ConversationAgentView>,
) -> usize {
    let (all, longest) = unlisted
        .map(|view| encoded_len(view) + 1)
        .fold((0, 0), |(all, longest), size| {
            (all + size, longest.max(size))
        });
    all.min(longest + MAX_CHANGED_VIEW_BYTES)
}

pub(crate) fn unlisted_views(
    changed: &[ConversationAgentView],
    messages: &[ConversationMessage],
    room: usize,
) -> Vec<ConversationAgentView> {
    let mut left = room;
    unlisted(changed, messages)
        .filter(|view| {
            let rest = left.checked_sub(encoded_len(view) + 1);
            left = rest.unwrap_or(left);
            rest.is_some()
        })
        .cloned()
        .collect()
}
