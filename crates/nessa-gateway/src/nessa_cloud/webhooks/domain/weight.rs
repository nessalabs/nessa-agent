use super::state::HooksState;
use super::types::{DeadLetterEntry, HookRecord};

const STATE: usize = 320;
const ADDRESS: usize = 450;
const SET_ASIDE: usize = 190;
const LOOSE_END: usize = 32;

fn text(text: &str) -> usize {
    let escaped = text.bytes().filter(|byte| matches!(byte, b'"' | b'\\'));
    text.len() + escaped.count()
}

pub(super) fn address(hook: &HookRecord) -> usize {
    let creator = hook.creator();
    ADDRESS
        + text(hook.hook_id().as_str())
        + text(hook.label().as_str())
        + text(hook.provider().as_str())
        + text(hook.conversation_id())
        + text(hook.url())
        + hook.signing_secret().map_or(0, |one| text(one.as_str()))
        + text(&creator.organization_id)
        + text(&creator.principal_id)
        + text(&creator.credential_id)
}

fn set_aside(entry: &DeadLetterEntry) -> usize {
    let hook = entry.hook().map_or(0, |hook| {
        text(hook.hook_id.as_str())
            + hook.label.as_ref().map_or(0, |one| text(one.as_str()))
            + hook.provider.map_or(0, |one| text(one.as_str()))
    });
    SET_ASIDE
        + text(entry.id())
        + entry.conversation_id().map_or(0, text)
        + entry.reason().as_str().len()
        + hook
}

pub(super) fn addresses(state: &HooksState) -> usize {
    state.hooks.iter().map(address).sum()
}

pub(super) fn whole(state: &HooksState) -> usize {
    let owner = state
        .owner
        .as_ref()
        .map_or(0, |owner| text(&owner.account) + text(&owner.device));
    let unfinished = state.unfinished.iter();
    let unfinished = unfinished.map(|one| LOOSE_END + text(&one.request) + text(&one.name));
    let leaving = state.leaving.iter();
    let leaving = leaving.map(|one| LOOSE_END + text(one.as_str()));
    STATE
        + owner
        + state.place.inbox().map_or(0, text)
        + state
            .chosen
            .as_ref()
            .map_or(0, |one| text(&one.conversation_id))
        + addresses(state)
        + state.dead_letters.iter().map(set_aside).sum::<usize>()
        + unfinished.sum::<usize>()
        + leaving.sum::<usize>()
}
