use nessa_auth::domain::Owner;
use nessa_contract_sessions::shapes::{
    Channel as WireChannel, ChannelPlace as WirePlace, ChannelTwin as WireTwin,
    ChannelTwinOf as WireTwinOf,
};
use nessa_conversation::application::{ChannelListing, DefaultChannel, PlacedChannel};
use nessa_conversation::domain::{Channel, ChannelId, ChannelPlace};
use nessa_issues::application::{SourceKind, SourceState, SourceView};
use nessa_product_values::shapes::{ApprovalMode, IssueSourceView, WorkOwner};
use nessa_session_view::domain::ConversationApprovalMode;

const DEFAULT_NAME: &str = "Conversations";

fn place(place: &ChannelPlace) -> WirePlace {
    WirePlace {
        version: place.version(),
        home_box: place.home().map(|home| home.as_str().to_owned()),
        twins: place
            .twins()
            .iter()
            .map(|twin| WireTwin {
                r#box: twin.box_id().as_str().to_owned(),
                channel: twin.channel().as_str().to_owned(),
            })
            .collect(),
    }
}

fn mode(mode: ConversationApprovalMode) -> ApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ApprovalMode::Ask,
        ConversationApprovalMode::Auto => ApprovalMode::Auto,
        ConversationApprovalMode::Full => ApprovalMode::Full,
    }
}

fn owner(owner: &Owner) -> WorkOwner {
    WorkOwner {
        kind: owner.subject().kind().to_owned(),
        id: owner.subject().id().to_owned(),
    }
}

pub(super) fn made(project: &Channel, at: &ChannelPlace) -> WireChannel {
    let defaults = project.defaults();
    WireChannel {
        channel_id: project.id().as_str().to_owned(),
        name: project.name().as_str().to_owned(),
        folder: project.folder().path.as_str().to_owned(),
        folder_made: project.folder().made,
        agent: Some(defaults.agent.name().to_owned()),
        model: Some(defaults.model.as_str().to_owned()),
        approval_mode: mode(defaults.mode),
        notes: project.notes().as_str().to_owned(),
        coordinator_conversation_id: Some(project.coordinator_id().to_string()),
        coordinator_on: project.coordinator_on(),
        created_at_ms: project.created_at_ms(),
        place: place(at),
        owner: owner(project.owner()),
        twin_of: project.twin_of().map(|root| WireTwinOf {
            gateway: root.gateway().to_owned(),
            channel: root.channel().as_str().to_owned(),
            coordinator: root.coordinator().map(ToString::to_string),
        }),
    }
}

fn default_one(default: &DefaultChannel, whose: &Owner) -> WireChannel {
    let coordinator = default.coordinator.as_ref();
    WireChannel {
        owner: owner(whose),
        channel_id: ChannelId::DEFAULT.to_owned(),
        name: DEFAULT_NAME.to_owned(),
        folder: default.folder.clone(),
        folder_made: false,
        agent: None,
        model: None,
        approval_mode: ApprovalMode::Ask,
        notes: String::new(),
        coordinator_conversation_id: coordinator
            .map(|coordinator| coordinator.coordinator_id().to_string()),
        coordinator_on: coordinator.is_some_and(|coordinator| coordinator.coordinator_on()),
        created_at_ms: 0,
        place: place(&default.place),
        twin_of: None,
    }
}

pub(super) fn placed(project: &PlacedChannel, whose: &Owner) -> WireChannel {
    match project {
        PlacedChannel::Default(default) => default_one(default, whose),
        PlacedChannel::Made(project, at) => made(project, at),
    }
}

pub(super) fn listed(
    listing: &ChannelListing,
    after: Option<&ChannelId>,
    whose: &Owner,
) -> Option<Vec<WireChannel>> {
    let row = |project: &Channel| {
        let at = listing.places.get(project.id());
        made(project, &at.cloned().unwrap_or_default())
    };
    let Some(after) = after else {
        let default = listing.default.as_ref();
        return Some(
            default
                .map(|default| default_one(default, whose))
                .into_iter()
                .chain(listing.channels.iter().map(row))
                .collect(),
        );
    };
    let at = listing
        .channels
        .iter()
        .position(|project| project.id() == after)?;
    Some(listing.channels[at + 1..].iter().map(row).collect())
}

pub(super) fn issues(view: &SourceView) -> Option<IssueSourceView> {
    let (kind, repository, repository_id) = match &view.kind {
        SourceKind::Nessa => return None,
        SourceKind::Provider(_) => ("provider", None, None),
        SourceKind::Github(github) => (
            "github",
            Some(github.name.to_string()),
            Some(github.repo_id),
        ),
    };
    let state = match view.state {
        SourceState::Pending => "pending",
        SourceState::Armed => "armed",
    };
    Some(IssueSourceView {
        kind: kind.to_owned(),
        repository,
        repository_id,
        state: state.to_owned(),
    })
}

#[cfg(test)]
#[path = "answers_tests.rs"]
mod tests;
