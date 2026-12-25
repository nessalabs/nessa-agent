use nessa_auth::domain::CredentialId;
use nessa_contract_people::shapes::{SessionCapability, SessionToolPolicy, SessionToolPreset};
use nessa_conversation::application::MAX_POLICY_REVISION;
use nessa_conversation::domain::{
    Capabilities, Capability, ToolChoice, ToolPolicy, ToolPreset, ToolRules,
};
use nessa_gateway_frame::Refused;
use nessa_session_view::domain::ConversationId;

use super::invalid;

pub(super) fn chat<E>(id: &str) -> Result<ConversationId, Refused<E>> {
    ConversationId::new(id).map_err(|_| invalid())
}

pub(super) fn credential<E>(id: String) -> Result<CredentialId, Refused<E>> {
    CredentialId::new(id).map_err(|_| invalid())
}

pub(super) fn revision<E>(expected: Option<u64>) -> Result<Option<u64>, Refused<E>> {
    match expected {
        Some(revision) if revision > MAX_POLICY_REVISION => Err(invalid()),
        expected => Ok(expected),
    }
}

pub(super) fn capabilities<E>(names: &[SessionCapability]) -> Result<Capabilities, Refused<E>> {
    let named = Capabilities::from_names(names.iter().map(|name| name.as_str()));
    named.map_err(|_| invalid())
}

pub(super) fn wire_capabilities(held: Capabilities) -> Vec<SessionCapability> {
    let every = [
        (Capability::Read, SessionCapability::Read),
        (Capability::Comment, SessionCapability::Comment),
        (Capability::Drive, SessionCapability::Drive),
    ];
    let held = every.into_iter().filter(|(one, _)| held.contains(*one));
    held.map(|(_, wire)| wire).collect()
}

pub(super) fn tool_policy<E>(policy: SessionToolPolicy) -> Result<ToolPolicy, Refused<E>> {
    match (policy.preset, policy.allow, policy.deny) {
        (Some(named), None, None) => Ok(ToolPolicy::preset(preset(named))),
        (None, Some(allow), Some(deny)) => {
            let rules = ToolRules::new(allow, deny);
            rules.map(ToolPolicy::rules).map_err(|_| invalid())
        }
        _ => Err(invalid()),
    }
}

pub(super) fn wire_policy(policy: &ToolPolicy) -> SessionToolPolicy {
    match policy.tools() {
        ToolChoice::Preset(named) => SessionToolPolicy {
            preset: Some(wire_preset(*named)),
            allow: None,
            deny: None,
        },
        ToolChoice::Rules(rules) => SessionToolPolicy {
            preset: None,
            allow: Some(rules.allow().to_vec()),
            deny: Some(rules.deny().to_vec()),
        },
    }
}

fn preset(preset: SessionToolPreset) -> ToolPreset {
    match preset {
        SessionToolPreset::ReadOnlyTools => ToolPreset::ReadOnlyTools,
        SessionToolPreset::NoShell => ToolPreset::NoShell,
        SessionToolPreset::AskEverything => ToolPreset::AskEverything,
        SessionToolPreset::All => ToolPreset::All,
    }
}

fn wire_preset(preset: ToolPreset) -> SessionToolPreset {
    match preset {
        ToolPreset::ReadOnlyTools => SessionToolPreset::ReadOnlyTools,
        ToolPreset::NoShell => SessionToolPreset::NoShell,
        ToolPreset::AskEverything => SessionToolPreset::AskEverything,
        ToolPreset::All => SessionToolPreset::All,
    }
}
