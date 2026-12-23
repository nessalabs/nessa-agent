//! `channel.create` and `channel.list`: the person's channels on the wire.
//!
//! ```text
//! channel.create ──▶ admitted as `conversation.write` (a paired session is refused)
//!   ──▶ params ──▶ ChannelRequest (each value checked; a bad one is invalid_request)
//!   ──▶ ConversationService::create_channel ──▶ { channel } | its ChannelErrorCode
//! channel.list ──▶ ConversationService::list_channels
//!   ──▶ the default channel first, then the stored ones ──▶ cut to one frame
//! channel.setCoordinator ──▶ default? ── ConversationService::set_default_coordinator
//!                            └─ made ── ConversationService::set_channel_coordinator
//!   (channel.settings, audited) ──▶ { channel }, the same main conversation
//! channel.setHome ──▶ ConversationService::set_channel_home (channel.settings, audited,
//!   compare-and-set on the place version, box held by this gateway) ──▶ { channel }
//! owner.transfer ──▶ registry admission held (no member change, disable or
//!   group delete lands meanwhile) ──▶ ConversationService::transfer_owner
//!   (the policy on both owners) ──▶ { from, to, conversations }
//! ```
//!
//! Giving work to a group, by `channel.create` with a group `owner` or by
//! `owner.transfer`, holds the registry's admission fence from before the
//! policy reads the caller's closure until the owner is written.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{
    ChannelError, ChannelListing, CopyRefusal, DefaultChannel, FolderRefusal, PlacedChannel,
    SeedChunk, SeedState, TransferredWork,
};
use crate::conversation::domain::{
    Channel, ChannelDefaults, ChannelId, ChannelName, ChannelNotes, ChannelPath, ChannelPlace,
    ChannelRequest, ChannelResources, ChannelTwin, PlaceBox, ProfileId, TwinOf,
};
use base64::Engine as _;
use nessa_auth::application::ports::AccessHold;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, Owner, OwnerRef, PrincipalId};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId,
};
use nessa_protocol::product::generated::{
    ApprovalMode, Channel as WireChannel, ChannelCreateParams, ChannelCreateResult,
    ChannelErrorCode, ChannelFolderPack, ChannelFolderPackParams, ChannelFolderPackResult,
    ChannelFolderReadParams, ChannelFolderReadResult, ChannelFolderSeedParams,
    ChannelFolderSeedResult, ChannelIcon, ChannelIconParams, ChannelIconResult, ChannelListParams,
    ChannelListResult, ChannelPlace as WirePlace, ChannelSetCoordinatorParams,
    ChannelSetCoordinatorResult, ChannelSetDefaultsParams, ChannelSetDefaultsResult,
    ChannelSetHomeParams, ChannelSetHomeResult, ChannelTwin as WireTwin,
    ChannelTwinOf as WireTwinOf, OwnerTransferParams, OwnerTransferResult, WorkOwner,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use std::path::PathBuf;

/// What the default channel is called in a list. It is never stored: its
/// folder is the gateway's configured workspace.
const DEFAULT_NAME: &str = "Conversations";

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(
            &frame.id,
            ChannelErrorCode::ConversationsNotConfigured.as_str(),
        );
    };
    let whose =
        match service.catalogue_owner(&super::conversation::caller(session, frame.id.clone())) {
            Ok(owner) => owner,
            Err(error) => return refused(&frame.id, error.into()),
        };
    match frame.method.as_str() {
        "channel.create" => {
            let Ok(params) = serde_json::from_value::<ChannelCreateParams>(frame.params) else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let Some(request) = channel_request(&params) else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            if state
                .agents
                .gateway_catalog
                .current()
                .agents()
                .get(request.defaults.agent)
                .is_none()
            {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            }
            let caller = super::conversation::caller(session, params.request_id.clone());
            let Some(owner) = requested_owner(&whose, params.owner.as_ref()) else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let _held = match give_hold(state, session, &owner).await {
                Ok(held) => held,
                Err(error) => return refused(&frame.id, error),
            };
            match super::issue_source::create_channel(
                state,
                caller,
                owner,
                params.request_id.clone(),
                request,
                params.issues.as_ref(),
            )
            .await
            {
                Ok((channel, issues)) => match service.channel_place(&channel).await {
                    Ok(place) => success(
                        &frame.id,
                        &ChannelCreateResult {
                            channel: wire_channel(&channel, &place),
                            issues,
                        },
                    ),
                    Err(error) => refused(&frame.id, error),
                },
                Err(super::issue_source::CreateRefused::Channel(error)) => {
                    refused(&frame.id, error)
                }
                Err(super::issue_source::CreateRefused::Invalid) => {
                    failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str())
                }
                Err(super::issue_source::CreateRefused::Source(code)) => {
                    failure(&frame.id, code.as_str())
                }
            }
        }
        "owner.transfer" => {
            let Some((params, work, caller)) =
                serde_json::from_value::<OwnerTransferParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let work = match (&params.channel_id, &params.conversation_id) {
                            (Some(channel), None) => TransferredWork::Channel(
                                ChannelId::new(channel).ok().filter(|id| !id.is_default())?,
                            ),
                            (None, Some(conversation)) => TransferredWork::Conversation(
                                ConversationId::new(conversation).ok()?,
                            ),
                            _ => return None,
                        };
                        let caller =
                            super::conversation::caller(session, params.request_id.clone());
                        Some((params, work, caller))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let Some(to) = requested_owner(&whose, Some(&params.to)) else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let profile = match params.profile_id.as_deref().map(ProfileId::new) {
                None => None,
                Some(Some(profile)) => Some(profile),
                Some(None) => return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str()),
            };
            let _held = match give_hold(state, session, &to).await {
                Ok(held) => held,
                Err(error) => return refused(&frame.id, error),
            };
            match service
                .transfer_owner(&caller, &work, to, profile.as_ref())
                .await
            {
                Ok(moved) => success(
                    &frame.id,
                    &OwnerTransferResult {
                        from: wire_owner(&moved.from),
                        to: wire_owner(&moved.to),
                        conversations: u64::try_from(moved.conversations).unwrap_or(u64::MAX),
                    },
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.list" => {
            let params = if frame.params.is_null() {
                ChannelListParams { after: None }
            } else {
                match serde_json::from_value::<ChannelListParams>(frame.params) {
                    Ok(params) => params,
                    Err(_) => return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str()),
                }
            };
            let after = match params.after.as_deref().map(ChannelId::new) {
                None => None,
                Some(Ok(id)) if !id.is_default() => Some(id),
                Some(_) => return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str()),
            };
            let caller = super::conversation::caller(session, frame.id.clone());
            match service.list_channels(&caller).await {
                // A cursor names a channel an earlier page listed; one the
                // caller has none under is no place to go on from.
                Ok(listing)
                    if after.as_ref().is_some_and(|after| {
                        !listing.channels.iter().any(|channel| channel.id() == after)
                    }) =>
                {
                    failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str())
                }
                Ok(listing) => success(
                    &frame.id,
                    &fitted(listed(listing, after.as_ref(), &whose), &frame.id),
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.setCoordinator" => {
            let Some((params, channel)) =
                serde_json::from_value::<ChannelSetCoordinatorParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        Some((params, channel))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, params.request_id);
            let switched = if channel.is_default() {
                service
                    .set_default_coordinator(&caller, params.on)
                    .await
                    .map(|default| wire_default(&default, &whose))
            } else {
                match service
                    .set_channel_coordinator(&caller, &channel, params.on)
                    .await
                {
                    Ok(channel) => service
                        .channel_place(&channel)
                        .await
                        .map(|place| wire_channel(&channel, &place)),
                    Err(error) => Err(error),
                }
            };
            match switched {
                Ok(channel) => success(&frame.id, &ChannelSetCoordinatorResult { channel }),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.setDefaults" => {
            let Some((params, channel, agent, model)) =
                serde_json::from_value::<ChannelSetDefaultsParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        let agent = nessa_types::agents::AgentId::parse(&params.agent)?;
                        let model = nessa_protocol::conversation::domain::ConversationModelId::new(
                            params.model.clone(),
                        )
                        .ok()?;
                        Some((params, channel, agent, model))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, params.request_id);
            let set = match service
                .set_channel_defaults(&caller, &channel, agent, model)
                .await
            {
                Ok(channel) => service
                    .channel_place(&channel)
                    .await
                    .map(|place| wire_channel(&channel, &place)),
                Err(error) => Err(error),
            };
            match set {
                Ok(channel) => success(&frame.id, &ChannelSetDefaultsResult { channel }),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.setHome" => {
            let Some((params, channel, home)) =
                serde_json::from_value::<ChannelSetHomeParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        let home = match &params.home {
                            Some(home) => Some(twin(home)?),
                            None => None,
                        };
                        Some((params, channel, home))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, params.request_id);
            match service
                .set_channel_home(&caller, &channel, params.expected_version, home)
                .await
            {
                Ok(PlacedChannel::Default(default)) => success(
                    &frame.id,
                    &ChannelSetHomeResult {
                        channel: wire_default(&default, &whose),
                    },
                ),
                Ok(PlacedChannel::Made(channel, place)) => success(
                    &frame.id,
                    &ChannelSetHomeResult {
                        channel: wire_channel(&channel, &place),
                    },
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.folderPack" => {
            let Some((params, channel)) =
                serde_json::from_value::<ChannelFolderPackParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        Some((params, channel))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, params.request_id);
            match service.pack_channel_folder(&caller, &channel).await {
                Ok(pack) => success(
                    &frame.id,
                    &ChannelFolderPackResult {
                        pack: ChannelFolderPack {
                            size: pack.size,
                            digest: pack.digest,
                            history: pack.history,
                        },
                    },
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.folderRead" => {
            let Some((params, channel)) =
                serde_json::from_value::<ChannelFolderReadParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        Some((params, channel))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, frame.id.clone());
            match service
                .read_channel_pack(&caller, &channel, params.digest, params.offset)
                .await
            {
                Ok(piece) => success(
                    &frame.id,
                    &ChannelFolderReadResult {
                        data: base64::engine::general_purpose::STANDARD.encode(piece),
                    },
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.icon" => {
            let Some(channel) = serde_json::from_value::<ChannelIconParams>(frame.params)
                .ok()
                .and_then(|params| ChannelId::new(&params.channel_id).ok())
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let caller = super::conversation::caller(session, frame.id.clone());
            match service
                .channel_icon(&caller, &channel, |bytes| fitted_icon(&bytes))
                .await
            {
                Ok(icon) => success(&frame.id, &ChannelIconResult { icon }),
                Err(error) => refused(&frame.id, error),
            }
        }
        "channel.folderSeed" => {
            let Some((params, channel, data)) =
                serde_json::from_value::<ChannelFolderSeedParams>(frame.params)
                    .ok()
                    .and_then(|params| {
                        let channel = ChannelId::new(&params.channel_id).ok()?;
                        let data = base64::engine::general_purpose::STANDARD
                            .decode(&params.data)
                            .ok()?;
                        Some((params, channel, data))
                    })
            else {
                return failure(&frame.id, ChannelErrorCode::InvalidRequest.as_str());
            };
            let chunk = SeedChunk {
                digest: params.digest,
                size: params.size,
                offset: params.offset,
                data,
            };
            let caller = super::conversation::caller(session, params.request_id);
            match service
                .seed_channel_folder(&caller, &channel, chunk.clone())
                .await
            {
                Ok(SeedState::Seeded) => success(
                    &frame.id,
                    &ChannelFolderSeedResult {
                        received: chunk.size,
                        seeded: true,
                    },
                ),
                Ok(SeedState::Receiving { received }) => success(
                    &frame.id,
                    &ChannelFolderSeedResult {
                        received,
                        seeded: false,
                    },
                ),
                Err(error) => refused(&frame.id, error),
            }
        }
        _ => failure(&frame.id, "unknown_method"),
    }
}

fn channel_request(params: &ChannelCreateParams) -> Option<ChannelRequest> {
    let path = |text: &str| ChannelPath::new(PathBuf::from(text)).ok();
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

fn twin(home: &WireTwin) -> Option<ChannelTwin> {
    let channel = ChannelId::new(&home.channel).ok()?;
    ChannelTwin::new(PlaceBox::new(&home.r#box).ok()?, channel).ok()
}

fn wire_place(place: &ChannelPlace) -> WirePlace {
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

fn wire_mode(mode: ConversationApprovalMode) -> ApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ApprovalMode::Ask,
        ConversationApprovalMode::Auto => ApprovalMode::Auto,
        ConversationApprovalMode::Full => ApprovalMode::Full,
    }
}

fn wire_channel(channel: &Channel, place: &ChannelPlace) -> WireChannel {
    let defaults = channel.defaults();
    WireChannel {
        channel_id: channel.id().as_str().to_owned(),
        name: channel.name().as_str().to_owned(),
        folder: channel.folder().path.as_str().to_owned(),
        folder_made: channel.folder().made,
        agent: Some(defaults.agent.name().to_owned()),
        model: Some(defaults.model.as_str().to_owned()),
        approval_mode: wire_mode(defaults.mode),
        notes: channel.notes().as_str().to_owned(),
        coordinator_conversation_id: Some(channel.coordinator_id().to_string()),
        coordinator_on: channel.coordinator_on(),
        created_at_ms: channel.created_at_ms(),
        place: wire_place(place),
        owner: wire_owner(channel.owner()),
        twin_of: channel.twin_of().map(|root| WireTwinOf {
            gateway: root.gateway().to_owned(),
            channel: root.channel().as_str().to_owned(),
            coordinator: root.coordinator().map(ToString::to_string),
        }),
    }
}

/// The default channel as the caller has it: the gateway's workspace, and
/// their own coordinator there when a channel store keeps one. It is always
/// the caller's own.
fn wire_default(default: &DefaultChannel, owner: &Owner) -> WireChannel {
    WireChannel {
        owner: wire_owner(owner),
        channel_id: ChannelId::DEFAULT.to_owned(),
        name: DEFAULT_NAME.to_owned(),
        folder: default.folder.clone(),
        folder_made: false,
        agent: None,
        model: None,
        approval_mode: ApprovalMode::Ask,
        notes: String::new(),
        coordinator_conversation_id: default
            .coordinator
            .as_ref()
            .map(|coordinator| coordinator.coordinator_id().to_string()),
        coordinator_on: default
            .coordinator
            .as_ref()
            .is_some_and(|coordinator| coordinator.coordinator_on()),
        created_at_ms: 0,
        place: wire_place(&default.place),
        twin_of: None,
    }
}

/// The default channel, then the stored ones; after `after`, only the stored
/// ones made after it. With no workspace configured the default channel has
/// no folder to show, and is left out.
fn listed(listing: ChannelListing, after: Option<&ChannelId>, owner: &Owner) -> ChannelListResult {
    let placed = |channel: &Channel| {
        wire_channel(
            channel,
            &listing
                .places
                .get(channel.id())
                .cloned()
                .unwrap_or_default(),
        )
    };
    let channels: Vec<WireChannel> = match after {
        Some(after) => listing
            .channels
            .iter()
            .skip_while(|channel| channel.id() != after)
            .skip(1)
            .map(placed)
            .collect(),
        None => listing
            .default
            .as_ref()
            .map(|default| wire_default(default, owner))
            .into_iter()
            .chain(listing.channels.iter().map(placed))
            .collect(),
    };
    ChannelListResult {
        channels,
        complete: true,
        cursor: None,
    }
}

/// As many channels as one frame holds. When some are left out, the page
/// says so and names its last channel as the cursor the next page starts
/// after: a response past the frame closes the socket. One stored channel
/// at its largest fits a frame beside the default one, so a cut page always
/// ends on a stored channel.
fn fitted(mut list: ChannelListResult, request_id: &str) -> ChannelListResult {
    let empty = ChannelListResult {
        channels: Vec::new(),
        complete: false,
        cursor: Some(format!("ch_{}", "a".repeat(10))),
    };
    let Ok(empty) = success(request_id, &empty).to_wire_text() else {
        return list;
    };
    let mut size = empty.len();
    let mut keep = 0;
    for (index, row) in list.channels.iter().enumerate() {
        let Ok(row) = serde_json::to_string(row) else {
            break;
        };
        size += row.len() + usize::from(index > 0);
        if size > MAX_PAYLOAD_BYTES as usize {
            break;
        }
        keep += 1;
    }
    if keep < list.channels.len() {
        list.channels.truncate(keep);
        list.complete = false;
        list.cursor = list
            .channels
            .last()
            .map(|channel| channel.channel_id.clone())
            .filter(|id| id != ChannelId::DEFAULT);
    }
    list
}

/// The owner a request names, in the caller's organization; omitted is the
/// caller. `None` for an id no owner can have.
fn requested_owner(whose: &Owner, wire: Option<&WorkOwner>) -> Option<Owner> {
    let Some(wire) = wire else {
        return Some(whose.clone());
    };
    let subject = match wire.kind.as_str() {
        "person" => OwnerRef::Person(PrincipalId::new(wire.id.clone()).ok()?),
        "group" => OwnerRef::Group(GroupId::new(wire.id.clone()).ok()?),
        _ => return None,
    };
    Some(Owner::new(whose.organization().clone(), subject))
}

fn wire_owner(owner: &Owner) -> WorkOwner {
    WorkOwner {
        kind: owner.subject().kind().to_owned(),
        id: owner.subject().id().to_owned(),
    }
}

/// The registry's admission, held while work is given to a group: a
/// membership change, disable or group delete waits until the owner is
/// written. Work given to a person needs none.
///
/// # Errors
/// `Unavailable` when the registry cannot be held, or this gateway has none.
async fn give_hold(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    owner: &Owner,
) -> Result<Option<AccessHold>, ChannelError> {
    state
        .group_hold(session.context().credential_id(), owner)
        .await
        .map_err(|_| ChannelError::Unavailable)
}

fn refused(request_id: &str, error: ChannelError) -> OutgoingMessage {
    let code = match error {
        ChannelError::InvalidInput => ChannelErrorCode::InvalidRequest,
        ChannelError::Forbidden => ChannelErrorCode::Forbidden,
        ChannelError::NotConfigured => ChannelErrorCode::ConversationsNotConfigured,
        ChannelError::Folder(FolderRefusal::NotFound) => ChannelErrorCode::ChannelFolderNotFound,
        ChannelError::Folder(FolderRefusal::NotADirectory) => {
            ChannelErrorCode::ChannelFolderNotADirectory
        }
        ChannelError::Folder(FolderRefusal::Refused) => ChannelErrorCode::ChannelFolderRefused,
        ChannelError::Folder(FolderRefusal::Unavailable) | ChannelError::Storage => {
            ChannelErrorCode::ChannelStorageUnavailable
        }
        ChannelError::ResourceNotFound => ChannelErrorCode::ChannelResourceNotFound,
        ChannelError::LimitReached => ChannelErrorCode::ChannelLimitReached,
        ChannelError::RequestConflict => ChannelErrorCode::ChannelRequestConflict,
        ChannelError::Unavailable => ChannelErrorCode::TemporarilyUnavailable,
        ChannelError::PlaceChanged => ChannelErrorCode::PlaceChanged,
        ChannelError::BoxNotFound => ChannelErrorCode::BoxNotFound,
        ChannelError::HoldsIssues => ChannelErrorCode::ChannelHoldsIssues,
        ChannelError::OwnerRequired => ChannelErrorCode::OwnerRequired,
        ChannelError::ProfileNotUsable => ChannelErrorCode::ProfileNotUsable,
        ChannelError::Copy(CopyRefusal::TooLarge) => ChannelErrorCode::ChannelFolderTooLarge,
        ChannelError::Copy(CopyRefusal::Gone) => ChannelErrorCode::ChannelCopyGone,
        ChannelError::Copy(CopyRefusal::Mismatch) => ChannelErrorCode::ChannelCopyMismatch,
        ChannelError::Copy(CopyRefusal::Invalid) => ChannelErrorCode::InvalidRequest,
        ChannelError::Copy(CopyRefusal::Unavailable) => ChannelErrorCode::ChannelStorageUnavailable,
    };
    tracing::info!(code = code.as_str(), "channel command refused");
    failure(request_id, code.as_str())
}

#[cfg(test)]
#[path = "../../tests/product/channel.rs"]
mod tests;

const ICON_BYTES: u64 = 64 * 1024;
const ICON_EDGE_PX: u32 = 128;

fn fitted_icon(bytes: &[u8]) -> Option<ChannelIcon> {
    let engine = base64::engine::general_purpose::STANDARD;
    if is_svg(bytes) {
        return (bytes.len() as u64 <= ICON_BYTES).then(|| ChannelIcon {
            media_type: "image/svg+xml".to_owned(),
            data: engine.encode(bytes),
        });
    }
    let limits = nessa_images::Limits::new(
        vec![nessa_images::Encoding::Png, nessa_images::Encoding::Jpeg],
        ICON_BYTES,
        ICON_EDGE_PX,
    )
    .ok()?;
    let fitted = nessa_images::normalize(bytes, &limits).ok()?;
    if !matches!(
        fitted.encoding,
        nessa_images::Encoding::Png | nessa_images::Encoding::Jpeg
    ) {
        return None;
    }
    Some(ChannelIcon {
        media_type: fitted.encoding.media_type().to_owned(),
        data: engine.encode(&fitted.bytes),
    })
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    let text = match std::str::from_utf8(head) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(&head[..error.valid_up_to()]).unwrap_or_default(),
    };
    let text = text.trim_start_matches('\u{feff}').trim_start();
    ["<svg", "<?xml", "<!--", "<!DOCTYPE svg"]
        .iter()
        .any(|start| text.starts_with(start))
        && text.contains("<svg")
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn the_icon_bound_is_the_schema_one() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let data = schema
            .pointer("/$defs/ChannelIcon/properties/data/maxLength")
            .or_else(|| schema.pointer("/definitions/ChannelIcon/properties/data/maxLength"))
            .and_then(serde_json::Value::as_u64)
            .unwrap();
        assert_eq!(ICON_BYTES.div_ceil(3) * 4, data);
    }

    #[test]
    fn an_svg_passes_as_it_is_and_a_large_one_is_no_icon() {
        let small = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>"#;
        let icon = fitted_icon(small).expect("a small svg is an icon");
        assert_eq!(icon.media_type, "image/svg+xml");
        let mut large = b"<svg>".to_vec();
        large.resize(70_000, b' ');
        assert!(fitted_icon(&large).is_none());
    }

    #[test]
    fn something_that_is_no_picture_is_no_icon() {
        assert!(fitted_icon(b"not a picture").is_none());
        assert!(!is_svg(b"<html><svg/></html>"));
    }
}
