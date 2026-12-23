use std::path::PathBuf;

use nessa_auth::domain::{GroupId, Owner, OwnerRef, PrincipalId};
use nessa_contract_sessions::shapes::{ChannelCreateParams, ChannelTwin as WireTwin};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelPath, ChannelRequest,
    ChannelResources, ChannelTwin, PlaceBox, TwinOf,
};
use nessa_issues::domain::GithubRepo;
use nessa_product_values::shapes::{ApprovalMode, IssueSource, WorkOwner};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;

fn path(text: &str) -> Option<ChannelPath> {
    ChannelPath::new(PathBuf::from(text)).ok()
}

pub(super) fn project(params: &ChannelCreateParams) -> Option<ChannelRequest> {
    Some(ChannelRequest {
        name: ChannelName::new(&params.name).ok()?,
        folder: match &params.folder {
            Some(folder) => Some(path(folder)?),
            None => None,
        },
        defaults: ChannelDefaults {
            agent: AgentId::parse(&params.agent)?,
            model: ConversationModelId::new(params.model.clone()).ok()?,
            mode: match params.approval_mode {
                None | Some(ApprovalMode::Ask) => ConversationApprovalMode::Ask,
                Some(ApprovalMode::Auto) => ConversationApprovalMode::Auto,
                Some(ApprovalMode::Full) => ConversationApprovalMode::Full,
            },
        },
        notes: ChannelNotes::new(params.notes.as_deref().unwrap_or("")).ok()?,
        resources: ChannelResources::new(
            params
                .resources
                .iter()
                .flatten()
                .map(|resource| path(resource))
                .collect::<Option<_>>()?,
        )
        .ok()?,
        coordinator_on: params.coordinator.unwrap_or(true),
        twin_of: match &params.twin_of {
            Some(root) => Some(
                TwinOf::new(&root.gateway, ChannelId::new(&root.channel).ok()?)
                    .ok()?
                    .sharing(match &root.coordinator {
                        Some(id) => Some(ConversationId::new(id).ok()?),
                        None => None,
                    }),
            ),
            None => None,
        },
        made_for: None,
    })
}

pub(super) fn twin(home: &WireTwin) -> Option<ChannelTwin> {
    let channel = ChannelId::new(&home.channel).ok()?;
    ChannelTwin::new(PlaceBox::new(&home.r#box).ok()?, channel).ok()
}

pub(super) fn owner(whose: &Owner, named: Option<&WorkOwner>) -> Option<Owner> {
    let Some(named) = named else {
        return Some(whose.clone());
    };
    let subject = match named.kind.as_str() {
        "person" => OwnerRef::Person(PrincipalId::new(named.id.clone()).ok()?),
        "group" => OwnerRef::Group(GroupId::new(named.id.clone()).ok()?),
        _ => return None,
    };
    Some(Owner::new(whose.organization().clone(), subject))
}

pub(super) fn repository(issues: Option<&IssueSource>) -> Option<Option<GithubRepo>> {
    let Some(source) = issues else {
        return Some(None);
    };
    if source.provider_id.is_some() {
        return None;
    }
    match (source.kind.as_str(), source.repository.as_deref()) {
        ("nessa", None) => Some(None),
        ("github", Some(repository)) => GithubRepo::parse(repository).ok().map(Some),
        _ => None,
    }
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
