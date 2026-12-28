use std::path::PathBuf;

use nessa_auth_ports::domain::{Owner, OwnerRef};
use nessa_contract_sessions::shapes::{ProjectTwin as WireTwin, ProjectsCreateParams};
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

pub(super) fn project(params: &ProjectsCreateParams) -> Option<ChannelRequest> {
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
                TwinOf::new(&root.gateway, ChannelId::new(&root.project).ok()?)
                    .ok()?
                    .sharing(chat(root.coordinator.as_deref())?)
                    .made_for(chat(root.session.as_deref())?),
            ),
            None => None,
        },
        made_for: None,
    })
}

fn chat(id: Option<&str>) -> Option<Option<ConversationId>> {
    id.map(|id| ConversationId::new(id).ok())
        .map_or(Some(None), |id| id.map(Some))
}

pub(super) fn twin(home: &WireTwin) -> Option<ChannelTwin> {
    let channel = ChannelId::new(&home.project).ok()?;
    ChannelTwin::new(PlaceBox::new(&home.r#box).ok()?, channel).ok()
}

pub(super) fn owner(whose: &Owner, named: Option<&WorkOwner>) -> Option<Owner> {
    let Some(named) = named else {
        return Some(whose.clone());
    };
    let subject = OwnerRef::parse(&named.kind, &named.id)?;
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
