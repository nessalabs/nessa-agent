//! `share.*`: a person shares their chat or project with another person or a
//! team of their organization, and reads what is shared with them.
//!
//! ```text
//! share.grant, share.revoke ──▶ the registry's admission, held to the end
//!   ──▶ ConversationService::share_change: Cedar share.grant / share.manage
//!   on the resource ──▶ a request already made answers its receipt
//!   ──▶ a grant's subject is an active person or a live team ──▶ one write
//! share.list ──▶ Cedar share.manage ──▶ the resource's shares
//! share.received ──▶ the shares naming the caller or a team they are in
//! share.chats ──▶ the chats in one project, each admitted by Cedar's
//!   conversation.read (a share of the project or of the chat)
//! share.candidates ──▶ the caller's organization only: its people (who
//!   reach its root, the caller first) and its live teams
//! ```
//!
//! A paired device acts for its owner's surface only and is refused: a share
//! is a person's decision, made from their own app.
use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::conversation::application::{
    ConversationError, ReceivedCursor, ResourceShare, ResourceShareTransition, ShareAnswer,
    ShareAsk, SharedWork, MAX_RECEIVED_PAGE,
};
use nessa_auth::application::group_admin::ReachingPerson;
use nessa_auth::application::resource_shares::{ShareRole, SharedKind};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::org_statement::{
    is_org_qualified, org_of_qualified, org_qualified, split_org_qualified,
};
use nessa_auth::domain::{GroupId, GroupStatus, OrganizationId, OwnerRef, PrincipalId};
use nessa_protocol::product::generated::{
    OwnerPerson, ShareAccessLevel, ShareCandidateTeam, ShareCandidatesParams,
    ShareCandidatesResult, ShareChangeResult, ShareChatsParams, ShareChatsResult, ShareErrorCode,
    ShareGrantParams, ShareListParams, ShareListResult, ShareReceivedCursor, ShareReceivedParams,
    ShareReceivedResult, ShareRevokeParams, ShareSubjectRef, ShareView, SharedResourceRef,
    WorkOwner,
};
use std::collections::{BTreeSet, HashMap};

/// The most people one `share.candidates` answer lists.
const MAX_CANDIDATE_PEOPLE: usize = 128;
/// The most teams one `share.candidates` answer lists.
const MAX_CANDIDATE_TEAMS: usize = 256;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    match super::read_access::paired_binding(state, session).await {
        Ok(None) => {}
        Ok(Some(_)) => return failure(&frame.id, "forbidden"),
        Err(code) => return failure(&frame.id, code),
    }
    let answer = match frame.method.as_str() {
        "share.grant" => grant(state, session, &frame).await,
        "share.revoke" => revoke(state, session, &frame).await,
        "share.list" => list(state, session, &frame).await,
        "share.received" => received(state, session, &frame).await,
        "share.candidates" => candidates(state, session, &frame).await,
        "share.chats" => chats(state, session, &frame).await,
        _ => Err(ShareErrorCode::InvalidRequest),
    };
    match answer {
        Ok(message) => message,
        Err(code) => {
            tracing::info!(code = code.as_str(), "share command refused");
            failure(&frame.id, code.as_str())
        }
    }
}

type Answer = Result<OutgoingMessage, ShareErrorCode>;

async fn grant(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: ShareGrantParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let ask = ShareAsk {
        kind,
        id,
        subject: subject(&params.subject)?,
        transition: ResourceShareTransition::Grant {
            role: role(params.access),
            ends_at_ms: params.ends_at_ms,
        },
        expected_revision: params.expected_revision,
        enterprise_subject: false,
    };
    change(state, session, frame, params.request_id, ask).await
}

async fn revoke(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: ShareRevokeParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let ask = ShareAsk {
        kind,
        id,
        subject: subject(&params.subject)?,
        transition: ResourceShareTransition::Revoke,
        expected_revision: params.expected_revision,
        enterprise_subject: false,
    };
    change(state, session, frame, params.request_id, ask).await
}

async fn change(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
    request_id: String,
    mut ask: ShareAsk,
) -> Answer {
    let _hold = state
        .admission_hold(session.context().credential_id())
        .await
        .map_err(|_| ShareErrorCode::ShareStoreUnavailable)?;
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let caller = super::conversation::caller(session, request_id.clone());
    let subject = ask.subject.clone();
    let organization = caller.organization_id.clone();
    let granting = matches!(ask.transition, ResourceShareTransition::Grant { .. });
    let now_ms = state.clock.unix_milliseconds();

    let (is_track_g_link, enterprise_share_subject) =
        if let Some(linked_org) = org_of_qualified(subject.id()) {
            let is_track_g_link = service
                .org_link()
                .await
                .map_err(code)?
                .is_some_and(|link| link.organization().as_str() == linked_org);
            if is_track_g_link {
                (true, None)
            } else {
                (
                    false,
                    resolve_enterprise_share_subject(state, &subject, linked_org, now_ms).await,
                )
            }
        } else {
            (false, None)
        };

    if enterprise_share_subject.is_some() {
        ask.enterprise_subject = true;
    }

    let eligible = async {
        if let Some(linked) = org_of_qualified(subject.id()) {
            if enterprise_share_subject.is_some() {
                return Ok(true);
            }
            return Ok(service
                .org_link()
                .await?
                .is_some_and(|link| link.organization().as_str() == linked));
        }
        match &subject {
            OwnerRef::Person(principal) => service.share_subject_active(&organization, principal),
            OwnerRef::Group(group) => {
                let groups = state
                    .accounts
                    .groups
                    .as_ref()
                    .ok_or(ConversationError::Unavailable)?;
                let view = groups
                    .groups(&organization)
                    .await
                    .map_err(|_| ConversationError::Unavailable)?;
                Ok(view
                    .groups
                    .iter()
                    .any(|live| &live.id == group && live.status == GroupStatus::Active))
            }
        }
    };
    let receipt = match service
        .share_change(&caller, ask, now_ms, eligible)
        .await
        .map_err(code)?
    {
        ShareAnswer::Done(receipt) => receipt,
        ShareAnswer::SubjectNotFound => return Err(ShareErrorCode::ShareSubjectNotFound),
    };

    if !is_track_g_link {
        if let (Some(share_subject), Some(enterprise), Some(visitor_rt)) = (
            enterprise_share_subject.or_else(|| {
                if !granting {
                    parse_enterprise_share_subject(&subject)
                } else {
                    None
                }
            }),
            state.accounts.enterprise.as_ref(),
            state.accounts.visitor.as_ref(),
        ) {
            if granting {
                let entry = visitor_rt.offers.offer(share_subject.clone());
                let answer = enterprise
                    .link
                    .offer(share_subject.clone(), entry.revision)
                    .await;
                if !matches!(
                    answer,
                    nessa_enterprise::application::ApplyAnswer::Committed
                        | nessa_enterprise::application::ApplyAnswer::Unchanged
                ) {
                    tracing::warn!(
                        ?share_subject,
                        revision = entry.revision,
                        ?answer,
                        "enterprise offer publish did not commit"
                    );
                }
            } else {
                let mut subjects = vec![subject.clone()];
                if let nessa_enterprise::domain::ShareSubject::Person(person) = &share_subject {
                    if let Some(view) = enterprise.link.cache().held() {
                        for org in view.orgs() {
                            if &org.organization != view.organization()
                                && view.is_joined(&org.organization)
                            {
                                if let Some(qualified) =
                                    org_qualified(org.organization.as_str(), person.as_str())
                                {
                                    if let Ok(principal) = PrincipalId::new(qualified) {
                                        let candidate = OwnerRef::Person(principal);
                                        if !subjects.contains(&candidate) {
                                            subjects.push(candidate);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if matches!(
                    service
                        .has_live_share_for_subject(&organization, &subjects, now_ms)
                        .await,
                    Ok(false)
                ) {
                    let was_live = visitor_rt
                        .offers
                        .get(&share_subject)
                        .is_some_and(|entry| entry.live);
                    if was_live {
                        if let Some(entry) = visitor_rt.offers.withdraw(&share_subject) {
                            let answer = enterprise
                                .link
                                .withdraw_offer(share_subject.clone(), entry.revision)
                                .await;
                            if !matches!(
                                answer,
                                nessa_enterprise::application::ApplyAnswer::Committed
                                    | nessa_enterprise::application::ApplyAnswer::Unchanged
                            ) {
                                tracing::warn!(
                                    ?share_subject,
                                    revision = entry.revision,
                                    ?answer,
                                    "enterprise withdraw_offer publish did not commit"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(success(
        &frame.id,
        &ShareChangeResult {
            request_id,
            applied: receipt.applied,
            revision: receipt.revision,
        },
    ))
}

fn parse_enterprise_share_subject(
    subject: &OwnerRef,
) -> Option<nessa_enterprise::domain::ShareSubject> {
    let raw = subject.id();
    let rest = raw.strip_prefix("org:")?;
    let (org_str, local) = rest.split_once('/')?;
    match subject {
        OwnerRef::Person(_) => {
            let person = nessa_enterprise::domain::PersonId::new(local).ok()?;
            Some(nessa_enterprise::domain::ShareSubject::Person(person))
        }
        OwnerRef::Group(_) => {
            let organization = OrganizationId::new(org_str).ok()?;
            let group = GroupId::new(local).ok()?;
            Some(nessa_enterprise::domain::ShareSubject::Team {
                organization,
                group,
            })
        }
    }
}

async fn resolve_enterprise_share_subject(
    state: &ProductRouteState,
    subject: &OwnerRef,
    sibling_org_str: &str,
    now_ms: u64,
) -> Option<nessa_enterprise::domain::ShareSubject> {
    let enterprise = state.accounts.enterprise.as_ref()?;
    let view = enterprise.link.cache().held()?;
    if !nessa_enterprise::domain::fresh(&view, now_ms) {
        return None;
    }
    if !crate::enterprise::visitor::sharing_out_now(enterprise).await {
        return None;
    }
    let sibling_org = OrganizationId::new(sibling_org_str).ok()?;
    if sibling_org == *view.organization() || !view.is_joined(&sibling_org) {
        return None;
    }
    let sibling_entry = view.org(&sibling_org)?;
    if sibling_entry.effective_policy.sharing_in != nessa_enterprise::domain::Sharing::On {
        return None;
    }
    let share_subject = parse_enterprise_share_subject(subject)?;
    match &share_subject {
        nessa_enterprise::domain::ShareSubject::Person(person) => {
            let facts =
                nessa_enterprise::domain::sibling_facts(&view, &sibling_org, person, now_ms);
            if facts.active_member_of_signer {
                Some(share_subject)
            } else {
                None
            }
        }
        nessa_enterprise::domain::ShareSubject::Team {
            organization,
            group,
        } => {
            if organization != &sibling_org {
                return None;
            }
            if view
                .teams()
                .iter()
                .any(|team| team.organization == sibling_org && team.group == *group)
            {
                Some(share_subject)
            } else {
                None
            }
        }
    }
}

async fn list(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let params: ShareListParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let (kind, id) = resource(&params.resource)?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let shares = service.shares_on(&caller, kind, id).await.map_err(code)?;
    Ok(success(
        &frame.id,
        &ShareListResult {
            shares: views(service, &shares, None).await?,
            server_now_ms: state.clock.unix_milliseconds(),
        },
    ))
}

async fn received(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let params: ShareReceivedParams = if frame.params.is_null() {
        ShareReceivedParams { cursor: None }
    } else {
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?
    };
    let after = params
        .cursor
        .as_ref()
        .map(|cursor| {
            let (kind, id) = resource(&cursor.resource)?;
            Ok(ReceivedCursor {
                kind,
                id,
                subject: subject(&cursor.subject)?,
            })
        })
        .transpose()?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let now = state.clock.unix_milliseconds();
    let shares = service
        .shares_received(&caller, after)
        .await
        .map_err(code)?;
    let next = (shares.len() == MAX_RECEIVED_PAGE)
        .then(|| shares.last())
        .flatten()
        .map(|last| ShareReceivedCursor {
            resource: resource_ref(last.target.kind, &last.target.id),
            subject: subject_ref(&last.subject),
        });
    Ok(success(
        &frame.id,
        &ShareReceivedResult {
            shares: views(service, &shares, Some(now)).await?,
            next,
            server_now_ms: now,
        },
    ))
}

async fn chats(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let service = state
        .conversation
        .service
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let params: ShareChatsParams =
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let read = service
        .shared_chats(&caller, &params.channel_id)
        .await
        .map_err(code)?;
    Ok(success(
        &frame.id,
        &ShareChatsResult {
            chats: read
                .chats
                .into_iter()
                .map(super::conversation::wire_summary)
                .collect(),
            complete: read.complete,
        },
    ))
}

/// Who in the caller's organization work may be shared with: the people
/// who reach its root group, which is every active person of that
/// organization and nobody else, and its live teams with how many of those
/// people reach each. Both are read from the caller's own organization;
/// share.grant still decides each share.
async fn candidates(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Answer {
    let params: ShareCandidatesParams = if frame.params.is_null() {
        ShareCandidatesParams { query: None }
    } else {
        serde_json::from_value(frame.params.clone()).map_err(|_| ShareErrorCode::InvalidRequest)?
    };
    let needle = params.query.as_deref().map(str::to_lowercase);
    let matches = |text: &str| {
        needle
            .as_deref()
            .is_none_or(|needle| text.to_lowercase().contains(needle))
    };
    let groups = state
        .accounts
        .groups
        .as_ref()
        .ok_or(ShareErrorCode::ShareStoreUnavailable)?;
    let context = session.context();
    let organization = context.organization_id();
    let reach = groups
        .owners(organization, context.principal_id())
        .await
        .map_err(|error| {
            if error.is_momentary() {
                ShareErrorCode::ShareStoreUnavailable
            } else {
                ShareErrorCode::InvalidRequest
            }
        })?;
    let Some(root) = reach.groups.into_iter().find(|group| group.depth == 0) else {
        return Err(ShareErrorCode::ShareStoreUnavailable);
    };
    let view = groups
        .groups(organization)
        .await
        .map_err(|_| ShareErrorCode::ShareStoreUnavailable)?;
    let active: BTreeSet<&PrincipalId> =
        root.people.iter().map(|person| &person.principal).collect();
    let mut people: Vec<_> = root
        .people
        .iter()
        .filter(|person| {
            matches(person.principal.as_str())
                || person
                    .name
                    .as_ref()
                    .is_some_and(|name| matches(name.as_str()))
        })
        .cloned()
        .collect();
    people.sort_by(|a, b| {
        b.you
            .cmp(&a.you)
            .then_with(|| a.name.is_none().cmp(&b.name.is_none()))
            .then_with(|| {
                let key = |person: &ReachingPerson| {
                    person
                        .name
                        .as_ref()
                        .map(|name| name.as_str().to_lowercase())
                };
                key(a).cmp(&key(b))
            })
            .then_with(|| a.principal.cmp(&b.principal))
    });
    let live: Vec<_> = view
        .groups
        .iter()
        .filter(|group| group.organization == *organization && group.status == GroupStatus::Active)
        .collect();
    let mut children: HashMap<&GroupId, Vec<&GroupId>> = HashMap::new();
    for group in &live {
        if let Some(parent) = &group.parent {
            children.entry(parent).or_default().push(&group.id);
        }
    }
    let reached = |team: &GroupId| -> usize {
        let mut inside = vec![team];
        let mut seen = BTreeSet::new();
        while let Some(next) = inside.pop() {
            if seen.insert(next) {
                inside.extend(children.get(next).into_iter().flatten().copied());
            }
        }
        view.members
            .iter()
            .filter(|member| seen.contains(&member.group) && active.contains(&member.principal))
            .map(|member| &member.principal)
            .collect::<BTreeSet<_>>()
            .len()
    };
    let mut teams: Vec<ShareCandidateTeam> = live
        .iter()
        .filter(|group| matches(group.name.as_str()) || matches(group.id.as_str()))
        .map(|group| ShareCandidateTeam {
            id: group.id.as_str().to_owned(),
            name: group.name.as_str().to_owned(),
            people: if group.parent.is_none() {
                u64::try_from(active.len()).unwrap_or(u64::MAX)
            } else {
                u64::try_from(reached(&group.id)).unwrap_or(u64::MAX)
            },
        })
        .collect();
    teams.sort_by(|a, b| {
        (a.id != root.id.as_str())
            .cmp(&(b.id != root.id.as_str()))
            .then_with(|| a.name.cmp(&b.name))
    });
    let room = super::owners::FRAME_ROOM;
    let (teams, all_teams) = super::owners::within_frame(teams, MAX_CANDIDATE_TEAMS, room / 2);
    let teams_bytes = serde_json::to_vec(&teams).map_or(room, |bytes| bytes.len());
    let people = people
        .into_iter()
        .map(|person| OwnerPerson {
            principal_id: person.principal.as_str().to_owned(),
            display_name: person.name.map(|name| name.as_str().to_owned()),
            you: person.you,
        })
        .collect();
    let (people, all_people) = super::owners::within_frame(
        people,
        MAX_CANDIDATE_PEOPLE,
        room.saturating_sub(teams_bytes),
    );
    Ok(success(
        &frame.id,
        &ShareCandidatesResult {
            people,
            teams,
            complete: all_people && all_teams,
        },
    ))
}

fn resource(reference: &SharedResourceRef) -> Result<(SharedKind, String), ShareErrorCode> {
    let kind = SharedKind::parse(&reference.kind).ok_or(ShareErrorCode::InvalidRequest)?;
    if reference.id.is_empty() {
        return Err(ShareErrorCode::InvalidRequest);
    }
    Ok((kind, reference.id.clone()))
}

fn subject(reference: &ShareSubjectRef) -> Result<OwnerRef, ShareErrorCode> {
    let id = match &reference.organization_id {
        Some(organization) => OrganizationId::new(organization.as_str())
            .ok()
            .and_then(|organization| org_qualified(&organization, &reference.id))
            .ok_or(ShareErrorCode::InvalidRequest)?,
        None if is_org_qualified(&reference.id) => return Err(ShareErrorCode::InvalidRequest),
        None => reference.id.clone(),
    };
    OwnerRef::parse(&reference.kind, &id).ok_or(ShareErrorCode::InvalidRequest)
}

fn role(access: ShareAccessLevel) -> ShareRole {
    match access {
        ShareAccessLevel::Read => ShareRole::Read,
        ShareAccessLevel::Comment => ShareRole::Comment,
        ShareAccessLevel::Use => ShareRole::Use,
    }
}

fn access(role: ShareRole) -> ShareAccessLevel {
    match role {
        ShareRole::Read => ShareAccessLevel::Read,
        ShareRole::Comment => ShareAccessLevel::Comment,
        ShareRole::Use => ShareAccessLevel::Use,
    }
}

fn resource_ref(kind: SharedKind, id: &str) -> SharedResourceRef {
    SharedResourceRef {
        kind: kind.as_str().to_owned(),
        id: id.to_owned(),
    }
}

fn subject_ref(subject: &OwnerRef) -> ShareSubjectRef {
    let (organization_id, id) = match split_org_qualified(subject.id()) {
        Some((organization, id)) => (Some(organization.to_owned()), id.to_owned()),
        None => (None, subject.id().to_owned()),
    };
    ShareSubjectRef {
        kind: subject.kind().to_owned(),
        id,
        organization_id,
    }
}

async fn views(
    service: &crate::conversation::application::ConversationService,
    shares: &[ResourceShare],
    ended_at: Option<u64>,
) -> Result<Vec<ShareView>, ShareErrorCode> {
    let mut views = Vec::with_capacity(shares.len());
    for share in shares {
        let ended = ended_at
            .zip(share.ends_at_ms)
            .is_some_and(|(now, ends)| ends <= now);
        let work = if ended {
            None
        } else {
            service.shared_work(&share.target).await.map_err(code)?
        };
        views.push(view(share, work.as_ref()));
    }
    Ok(views)
}

fn view(share: &ResourceShare, work: Option<&SharedWork>) -> ShareView {
    ShareView {
        resource: resource_ref(share.target.kind, &share.target.id),
        owner: work.map(|work| WorkOwner {
            kind: work.owner.subject().kind().to_owned(),
            id: work.owner.subject().id().to_owned(),
        }),
        title: work.and_then(|work| work.title.clone()),
        lead: work.and_then(|work| work.lead.clone()),
        subject: subject_ref(&share.subject),
        access: access(share.role),
        ends_at_ms: share.ends_at_ms,
        shared_by: share.shared_by.as_str().to_owned(),
        shared_at_ms: share.shared_at_ms,
        revision: share.revision,
    }
}

fn code(error: ConversationError) -> ShareErrorCode {
    match error {
        ConversationError::InvalidInput => ShareErrorCode::InvalidRequest,
        ConversationError::NotFound
        | ConversationError::Deleted
        | ConversationError::ChannelNotFound => ShareErrorCode::ShareNotFound,
        ConversationError::ShareGrantChanged => ShareErrorCode::ShareChanged,
        ConversationError::Capacity => ShareErrorCode::ShareCapacity,
        _ => ShareErrorCode::ShareStoreUnavailable,
    }
}
