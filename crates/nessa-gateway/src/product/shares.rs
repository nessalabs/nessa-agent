//! `share.*`: a person shares their chat or project with another person or a
//! team of their organization, and reads what is shared with them.
//!
//! ```text
//! share.grant, share.revoke ──▶ the registry's admission, held to the end
//!   ──▶ ConversationService::share_change: Cedar share.grant / share.manage
//!   on the resource ──▶ a request already made answers its receipt
//!   ──▶ a grant's subject is an active person or a live team ──▶ one write
//! share.received ──▶ the shares naming the caller or a team they are in
//! share.chats ──▶ the chats in one project, each admitted by Cedar's
//!   conversation.read (a share of the project or of the chat)
//! share.candidates ──▶ the caller's organization only: its people (who
//!   reach its root, the caller first) and its live teams
//! ```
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
use nessa_contract_people::shapes::{
    OwnerPerson, ShareAccessLevel, ShareCandidateTeam, ShareCandidatesParams,
    ShareCandidatesResult, ShareChangeResult, ShareChatsParams, ShareChatsResult, ShareErrorCode,
    ShareGrantParams, ShareListParams, ShareListResult, ShareReceivedCursor, ShareReceivedParams,
    ShareReceivedResult, ShareRevokeParams, ShareSubjectRef, ShareView, SharedResourceRef,
};
use nessa_product_values::shapes::WorkOwner;
use std::collections::{BTreeSet, HashMap};

/// The most people one `share.candidates` answer lists.
const MAX_CANDIDATE_PEOPLE: usize = 128;
/// The most teams one `share.candidates` answer lists.
const MAX_CANDIDATE_TEAMS: usize = 256;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    acts_for: Option<&PrincipalId>,
    frame: RequestFrame,
) -> OutgoingMessage {
    if acts_for.is_none()
        && !super::socket::is_guest(session)
        && !session
            .context()
            .credential_id()
            .as_str()
            .starts_with(nessa_auth::application::session::VISITOR_CREDENTIAL_PREFIX)
    {
        if let Err(code) = super::socket::admit_grant(state, session, "owner.surface").await {
            return failure(&frame.id, code);
        }
    }
    let answer = match frame.method.as_str() {
        "share.grant" => grant(state, session, &frame).await,
        "share.revoke" => revoke(state, session, &frame).await,
        "share.list" => list(state, session, &frame).await,
        "share.received" => received(state, session, acts_for, &frame).await,
        "share.candidates" => candidates(state, session, acts_for, &frame).await,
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

    let enterprise_offer_subject = if !is_track_g_link {
        enterprise_share_subject.clone().or_else(|| {
            if !granting {
                parse_enterprise_share_subject(&subject)
            } else {
                None
            }
        })
    } else {
        None
    };

    let _offer_sync = match (
        enterprise_offer_subject.is_some(),
        state.accounts.visitor.as_ref(),
    ) {
        (true, Some(visitor_rt)) => Some(visitor_rt.offer_sync.lock().await),
        _ => None,
    };
    let now_ms = state.clock.unix_milliseconds();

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

    if let (Some(share_subject), Some(enterprise), Some(visitor_rt)) = (
        enterprise_offer_subject,
        state.accounts.enterprise.as_ref(),
        state.accounts.visitor.as_ref(),
    ) {
        if granting {
            if matches!(
                service
                    .has_live_share_for_subject(
                        &organization,
                        std::slice::from_ref(&subject),
                        now_ms
                    )
                    .await,
                Ok(true)
            ) {
                let entry = visitor_rt.offers.offer(share_subject.clone());
                let answer = enterprise
                    .link
                    .offer(share_subject.clone(), entry.revision)
                    .await;
                if matches!(
                    answer,
                    nessa_enterprise::application::ApplyAnswer::Committed
                        | nessa_enterprise::application::ApplyAnswer::Unchanged
                ) {
                    visitor_rt
                        .offers
                        .confirm_publish(&share_subject, entry.revision);
                } else {
                    tracing::warn!(
                        ?share_subject,
                        revision = entry.revision,
                        ?answer,
                        "enterprise offer publish did not commit"
                    );
                    if matches!(
                        answer,
                        nessa_enterprise::application::ApplyAnswer::Busy
                            | nessa_enterprise::application::ApplyAnswer::Unreachable
                    ) {
                        visitor_rt.offer_reconcile_wake.notify_one();
                    }
                }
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
                                org_qualified(&org.organization, person.as_str())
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
                        if matches!(
                            answer,
                            nessa_enterprise::application::ApplyAnswer::Committed
                                | nessa_enterprise::application::ApplyAnswer::Unchanged
                        ) {
                            visitor_rt
                                .offers
                                .confirm_withdraw(&share_subject, entry.revision);
                        } else {
                            tracing::warn!(
                                ?share_subject,
                                revision = entry.revision,
                                ?answer,
                                "enterprise withdraw_offer publish did not commit"
                            );
                            if matches!(
                                answer,
                                nessa_enterprise::application::ApplyAnswer::Busy
                                    | nessa_enterprise::application::ApplyAnswer::Unreachable
                            ) {
                                visitor_rt.offer_reconcile_wake.notify_one();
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
    let (org_str, local) = split_org_qualified(subject.id())?;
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

pub async fn restore_enterprise_offers(
    service: &crate::conversation::application::ConversationService,
    organization: &OrganizationId,
    enterprise: &nessa_enterprise::link::application::LinkedOrganization,
    visitor_rt: &super::visitor::VisitorRuntime,
    now_ms: u64,
) -> bool {
    let _offer_sync = visitor_rt.offer_sync.lock().await;
    let Some(view) = enterprise.link.cache().held() else {
        return false;
    };
    let track_g_org = service
        .org_link()
        .await
        .ok()
        .flatten()
        .map(|link| link.organization().clone());
    let subject_rows = match service
        .live_org_qualified_share_subjects(organization, now_ms)
        .await
    {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(
                ?error,
                "could not read live cross-org shares at startup; enterprise offers not restored"
            );
            return true;
        }
    };
    let mut live_shares: std::collections::BTreeMap<nessa_enterprise::domain::ShareSubject, u64> =
        std::collections::BTreeMap::new();
    let mut withdrawn_floors: std::collections::BTreeMap<
        nessa_enterprise::domain::ShareSubject,
        u64,
    > = std::collections::BTreeMap::new();
    for row in subject_rows {
        if let (Some(track_g), Some(org_str)) = (&track_g_org, org_of_qualified(row.subject.id())) {
            if track_g.as_str() == org_str {
                continue;
            }
        }
        if let Some(share_subject) = parse_enterprise_share_subject(&row.subject) {
            if row.live {
                live_shares
                    .entry(share_subject)
                    .and_modify(|existing| *existing = (*existing).max(row.max_sequence))
                    .or_insert(row.max_sequence);
            } else {
                withdrawn_floors
                    .entry(share_subject)
                    .and_modify(|existing| *existing = (*existing).max(row.max_sequence))
                    .or_insert(row.max_sequence);
            }
        }
    }
    let view_offers: Vec<(nessa_enterprise::domain::ShareSubject, u64)> = view
        .offers()
        .iter()
        .filter(|offer| &offer.resource_org == organization)
        .map(|offer| (offer.subject.clone(), offer.offer_revision))
        .collect();
    let plan = visitor_rt.offers.restore_from_view_and_shares(
        view.is_joined(organization),
        view_offers,
        &live_shares,
        &withdrawn_floors,
    );
    let mut pending_retry = false;
    for (share_subject, revision) in plan.to_publish {
        let answer = enterprise.link.offer(share_subject.clone(), revision).await;
        if matches!(
            answer,
            nessa_enterprise::application::ApplyAnswer::Committed
                | nessa_enterprise::application::ApplyAnswer::Unchanged
        ) {
            visitor_rt.offers.confirm_publish(&share_subject, revision);
        } else {
            tracing::warn!(
                ?share_subject,
                revision,
                ?answer,
                "startup enterprise offer publish did not commit"
            );
            if matches!(
                answer,
                nessa_enterprise::application::ApplyAnswer::Busy
                    | nessa_enterprise::application::ApplyAnswer::Unreachable
            ) {
                pending_retry = true;
            }
        }
    }
    for (share_subject, revision) in plan.to_withdraw {
        let answer = enterprise
            .link
            .withdraw_offer(share_subject.clone(), revision)
            .await;
        if matches!(
            answer,
            nessa_enterprise::application::ApplyAnswer::Committed
                | nessa_enterprise::application::ApplyAnswer::Unchanged
        ) {
            visitor_rt.offers.confirm_withdraw(&share_subject, revision);
        } else {
            tracing::warn!(
                ?share_subject,
                revision,
                ?answer,
                "startup enterprise withdraw_offer publish did not commit"
            );
            if matches!(
                answer,
                nessa_enterprise::application::ApplyAnswer::Busy
                    | nessa_enterprise::application::ApplyAnswer::Unreachable
            ) {
                pending_retry = true;
            }
        }
    }
    pending_retry
}

async fn resolve_enterprise_share_subject(
    state: &ProductRouteState,
    subject: &OwnerRef,
    sibling_org_str: &str,
    now_ms: u64,
) -> Option<nessa_enterprise::domain::ShareSubject> {
    let enterprise = state.accounts.enterprise.as_ref()?;
    let visitor_rt = state.accounts.visitor.as_ref()?;
    let sibling_org = OrganizationId::new(sibling_org_str).ok()?;
    let share_subject = parse_enterprise_share_subject(subject)?;
    let sharing_out = nessa_enterprise::link::visitor::sharing_out_now(enterprise).await;
    let facts = match enterprise.link.cache().held() {
        Some(view) => {
            let sibling_joined =
                sibling_org != *view.organization() && view.is_joined(&sibling_org);
            let sibling_sharing_in = view.org(&sibling_org).is_some_and(|entry| {
                entry.effective_policy.sharing_in == nessa_enterprise::domain::Sharing::On
            });
            let subject_present = match &share_subject {
                nessa_enterprise::domain::ShareSubject::Person(person) => {
                    nessa_enterprise::domain::sibling_facts(&view, &sibling_org, person, now_ms)
                        .active_member_of_signer
                }
                nessa_enterprise::domain::ShareSubject::Team {
                    organization,
                    group,
                } => {
                    organization == &sibling_org
                        && view
                            .teams()
                            .iter()
                            .any(|team| team.organization == sibling_org && team.group == *group)
                }
            };
            nessa_enterprise::domain::VisitorShareGrantFacts {
                view_fresh: nessa_enterprise::domain::fresh(&view, now_ms),
                sharing_out,
                sibling_joined,
                sibling_sharing_in,
                subject_present,
            }
        }
        None => nessa_enterprise::domain::VisitorShareGrantFacts {
            view_fresh: false,
            sharing_out,
            sibling_joined: false,
            sibling_sharing_in: false,
            subject_present: false,
        },
    };
    match visitor_rt.policy.evaluate_share_grant(&facts) {
        nessa_enterprise::application::VisitorDecision::Allow => Some(share_subject),
        nessa_enterprise::application::VisitorDecision::Deny(_) => None,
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
    acts_for: Option<&PrincipalId>,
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
    let mut caller = super::conversation::caller(session, frame.id.clone());
    if let Some(person) = acts_for {
        caller.principal_id = person.clone();
    }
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
    acts_for: Option<&PrincipalId>,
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
        .owners(
            organization,
            acts_for.unwrap_or_else(|| context.principal_id()),
        )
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
    let room = nessa_protocol::protocol::LISTED_ROOM_BYTES;
    let (teams, all_teams) = nessa_gateway_frame::fit(teams, MAX_CANDIDATE_TEAMS, room / 2);
    let teams_bytes = serde_json::to_vec(&teams).map_or(room, |bytes| bytes.len());
    let people = people
        .into_iter()
        .map(|person| OwnerPerson {
            principal_id: person.principal.as_str().to_owned(),
            display_name: person.name.map(|name| name.as_str().to_owned()),
            you: person.you,
        })
        .collect();
    let (people, all_people) = nessa_gateway_frame::fit(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::application::{ConversationCaller, RequestedConversation};
    use crate::product::visitor::VisitorRuntime;
    use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
    use nessa_auth::adapters::local::{BootstrapRequest, LocalCredentialStore};
    use nessa_auth::adapters::pairing::NativeIdentity;
    use nessa_auth::application::dto::{
        CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
        OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
    };
    use nessa_auth::application::pairing::PrivateKeyMaterial;
    use nessa_auth::application::session::AuthenticateSession;
    use nessa_auth::domain::pairing::DeviceKey;
    use nessa_auth::domain::{AudienceId, ResourceId};
    use nessa_conversation_stores::infrastructure::LocalConversationStore;
    use nessa_enterprise::application::{
        ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, OrgBindAnswer,
        VisitorPolicyEvaluator,
    };
    use nessa_enterprise::domain::{
        AuthorityTlsRoots, Binding, Change, ClientId, EnterpriseId, EnterpriseName, EnterpriseView,
        HeldMark, IdentitySource, Issuer, Membership, MembershipSource, OrgEntry, OrgKeys, OrgName,
        OrgPolicy, OrgState, PersonId, PinnedKeys, Revision, ShareSubject, Standing, Subject,
        ViewParts, ViewPerson, DEFAULT_MAX_AGE_MS, DIGEST_BYTES,
    };
    use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;
    use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
    use nessa_enterprise::link::visitor::{OfferLedger, VisitorRoster, VisitorRosterConfig};
    use nessa_session_view::domain::ConversationId;
    use nessa_types::http_origin::HttpOrigin;
    use serde_json::json;
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::Arc;
    use zeroize::Zeroizing;

    struct FixedClock(AtomicU64);

    impl nessa_auth::application::ports::Clock for FixedClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0.load(Ordering::Acquire)
        }
    }

    struct NoopProbe;
    impl nessa_gateway_machines::agents::application::AgentProbe for NoopProbe {
        fn evidence(
            &self,
            _agent: nessa_types::agents::AgentId,
        ) -> Option<nessa_gateway_machines::agents::application::AgentProbeEvidence> {
            None
        }
    }

    struct NoopFeed;
    #[async_trait::async_trait]
    impl AuthorityFeed for NoopFeed {
        async fn view(
            &self,
            _organization: &OrganizationId,
            _after: Option<HeldMark>,
        ) -> FeedAnswer {
            FeedAnswer::Unreachable
        }
    }

    struct RecordingApply {
        offers: AtomicUsize,
        withdraws: AtomicUsize,
        last_offer_revision: AtomicU64,
    }

    impl RecordingApply {
        fn new() -> Self {
            Self {
                offers: AtomicUsize::new(0),
                withdraws: AtomicUsize::new(0),
                last_offer_revision: AtomicU64::new(0),
            }
        }
    }

    #[async_trait::async_trait]
    impl AuthorityApply for RecordingApply {
        async fn apply(&self, _organization: &OrganizationId, change: Change) -> ApplyAnswer {
            match change {
                Change::Offer { offer_revision, .. } => {
                    self.offers.fetch_add(1, Ordering::SeqCst);
                    self.last_offer_revision
                        .store(offer_revision.get(), Ordering::SeqCst);
                }
                Change::WithdrawOffer { .. } => {
                    self.withdraws.fetch_add(1, Ordering::SeqCst);
                }
                _ => {}
            }
            ApplyAnswer::Committed
        }

        async fn bind(
            &self,
            _organization: &OrganizationId,
            _binding: Binding,
            _email: Option<nessa_enterprise::domain::VerifiedEmail>,
            _display_name: nessa_auth::domain::PersonName,
        ) -> OrgBindAnswer {
            OrgBindAnswer::Unreachable
        }
    }

    struct NoopFence;
    impl nessa_auth::application::ports::RegistryFence for NoopFence {
        fn steady(&self) -> nessa_auth::application::ports::PortFuture<'_, Box<dyn Send>> {
            Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
        }
    }

    fn assert_ok_response(message: OutgoingMessage) {
        let OutgoingMessage::Response(response) = message else {
            panic!("expected response frame");
        };
        assert!(response.ok, "expected ok response, got {response:?}");
    }

    #[test]
    fn the_largest_page_of_candidates_fits_one_frame() {
        use nessa_gateway_frame::fit;
        let room = nessa_protocol::protocol::LISTED_ROOM_BYTES;
        let escaped = "\\".repeat(256);
        let person = || OwnerPerson {
            principal_id: escaped.clone(),
            display_name: Some("\u{1F600}".repeat(64)),
            you: false,
        };
        let team = || ShareCandidateTeam {
            id: escaped.clone(),
            name: "\u{1F600}".repeat(64),
            people: u64::MAX,
        };
        let (teams, _) = fit((0..300).map(|_| team()).collect(), 256, room / 2);
        let left = room - serde_json::to_vec(&teams).unwrap().len();
        let (people, _) = fit((0..300).map(|_| person()).collect(), 128, left);
        let page = ShareCandidatesResult {
            people,
            teams,
            complete: false,
        };
        let largest = nessa_protocol::protocol::MAX_PAYLOAD_BYTES as usize - 900;
        assert!(serde_json::to_vec(&page).unwrap().len() <= largest);
    }

    #[test]
    fn parse_enterprise_share_subject_uses_org_qualified_split() {
        let person = PersonId::from_random([5u8; 17]);
        let org = OrganizationId::new("org_a").unwrap();
        let qualified_person = org_qualified(&org, person.as_str()).unwrap();
        let parsed = parse_enterprise_share_subject(&OwnerRef::Person(
            PrincipalId::new(qualified_person).unwrap(),
        ));
        assert_eq!(parsed, Some(ShareSubject::Person(person)));

        let qualified_team = org_qualified(&org, "eng").unwrap();
        let parsed_team =
            parse_enterprise_share_subject(&OwnerRef::Group(GroupId::new(qualified_team).unwrap()));
        assert_eq!(
            parsed_team,
            Some(ShareSubject::Team {
                organization: org,
                group: GroupId::new("eng").unwrap(),
            })
        );

        let local_person = OwnerRef::Person(PrincipalId::new("kai").unwrap());
        assert_eq!(parse_enterprise_share_subject(&local_person), None);
    }

    #[tokio::test]
    async fn replayed_grant_after_revoke_does_not_resurrect_withdrawn_offer() {
        let now_ms = 1_000_000;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org_a").unwrap();
        let org_b = OrganizationId::new("org_b").unwrap();
        let kai = PersonId::from_random([11u8; 17]);
        let signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([4u8; 32]))).unwrap(),
        );
        let signer_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(signer.as_ref());
        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());

        let view = EnterpriseView::new(ViewParts {
            enterprise: enterprise_id,
            name: EnterpriseName::new("Acme").unwrap(),
            of_one: false,
            organization: org_b.clone(),
            revision: Revision::FIRST,
            issued_at_ms: now_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer: Issuer::new("https://idp.example").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            directory_caught_up: true,
            policy: OrgPolicy::OPEN,
            orgs: vec![
                OrgEntry {
                    organization: org_b.clone(),
                    name: OrgName::new("Org B").unwrap(),
                    state: OrgState::Joined,
                    keys: OrgKeys::new(vec![signer_key]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                    effective_policy: OrgPolicy::OPEN,
                },
                OrgEntry {
                    organization: org_a.clone(),
                    name: OrgName::new("Org A").unwrap(),
                    state: OrgState::Joined,
                    keys: OrgKeys::new(vec![DeviceKey::new([2u8; 32])]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                    effective_policy: OrgPolicy::OPEN,
                },
            ],
            people: vec![ViewPerson::from_parts(
                kai.clone(),
                BTreeSet::from([Binding {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    subject: Subject::new("sub-kai").unwrap(),
                }]),
                None,
                nessa_auth::domain::PersonName::new("Kai").unwrap(),
                Standing::Active,
                None,
                Revision::FIRST,
            )],
            memberships: BTreeSet::from([Membership {
                person: kai.clone(),
                organization: org_a.clone(),
            }]),
            carried: BTreeSet::new(),
            admins: BTreeSet::new(),
            teams: Vec::new(),
            team_members: Vec::new(),
            offers: BTreeSet::new(),
            recovery: None,
            authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        let signed_view = authority.sign_view(view).unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let issued = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(901).to_string()).unwrap();
        service
            .create(
                conv_id.clone(),
                ConversationCaller {
                    organization_id: org_b.clone(),
                    principal_id: PrincipalId::new("owner").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                RequestedConversation::default(),
            )
            .await
            .unwrap();

        let apply = Arc::new(RecordingApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));

        let mut state = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock,
                policy,
                owner_phone_purpose: auth.clone(),
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(Arc::new(service));
        state.accounts.enterprise = Some(Arc::new(
            nessa_enterprise::link::application::LinkedOrganization {
                link,
                registry: auth,
                fence: Arc::new(NoopFence),
                codec: None,
                connector: None,
                admin_relay: std::sync::RwLock::new(None),
                policy: None,
            },
        ));
        state.accounts.visitor = Some(Arc::new(VisitorRuntime {
            roster,
            offers: offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        }));

        let share_subject = ShareSubject::Person(kai.clone());
        let grant_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-grant",
            "method": "share.grant",
            "params": {
                "requestId": "r1",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state, &session, None, grant_frame.clone()).await);
        assert!(
            offers.get(&share_subject).is_some_and(|entry| entry.live),
            "grant must open a live enterprise offer"
        );
        assert_eq!(apply.offers.load(Ordering::SeqCst), 1);
        assert_eq!(apply.withdraws.load(Ordering::SeqCst), 0);

        let revoke_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-revoke",
            "method": "share.revoke",
            "params": {
                "requestId": "r2",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state, &session, None, revoke_frame).await);
        assert!(
            offers.get(&share_subject).is_some_and(|entry| !entry.live),
            "revoke of last share must withdraw enterprise offer"
        );
        assert_eq!(apply.offers.load(Ordering::SeqCst), 1);
        assert_eq!(apply.withdraws.load(Ordering::SeqCst), 1);

        assert_ok_response(dispatch(&state, &session, None, grant_frame).await);
        assert!(
            offers.get(&share_subject).is_some_and(|entry| !entry.live),
            "replayed share.grant after revoke must not resurrect withdrawn offer"
        );
        assert_eq!(apply.offers.load(Ordering::SeqCst), 1);
        assert_eq!(apply.withdraws.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn concurrent_revoke_and_grant_serialize_enterprise_offer_reconciliation() {
        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([4u8; 17]);

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([9u8; 32]))).unwrap(),
        );
        let signer_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(signer.as_ref());

        let view = EnterpriseView::new(ViewParts {
            enterprise: enterprise_id,
            name: EnterpriseName::new("Acme").unwrap(),
            of_one: false,
            organization: org_b.clone(),
            revision: Revision::new(1).unwrap(),
            issued_at_ms: now_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer: Issuer::new("https://idp.example").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            directory_caught_up: true,
            policy: OrgPolicy::OPEN,
            orgs: vec![
                OrgEntry {
                    organization: org_a.clone(),
                    name: OrgName::new("Org A").unwrap(),
                    keys: OrgKeys::new(vec![signer_key]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                    state: OrgState::Joined,
                    effective_policy: OrgPolicy::OPEN,
                },
                OrgEntry {
                    organization: org_b.clone(),
                    name: OrgName::new("Org B").unwrap(),
                    keys: OrgKeys::new(vec![signer_key]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                    state: OrgState::Joined,
                    effective_policy: OrgPolicy::OPEN,
                },
            ],
            people: vec![ViewPerson::from_parts(
                kai.clone(),
                BTreeSet::new(),
                None,
                nessa_auth::domain::PersonName::new("Kai").unwrap(),
                Standing::Active,
                None,
                Revision::new(1).unwrap(),
            )],
            memberships: BTreeSet::from([Membership {
                person: kai.clone(),
                organization: org_a.clone(),
            }]),
            carried: BTreeSet::new(),
            admins: BTreeSet::new(),
            teams: Vec::new(),
            team_members: Vec::new(),
            offers: BTreeSet::new(),
            recovery: None,
            authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        let signed_view = authority.sign_view(view).unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let issued = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_1 = ConversationId::new(&uuid::Uuid::from_u128(902).to_string()).unwrap();
        let conv_2 = ConversationId::new(&uuid::Uuid::from_u128(903).to_string()).unwrap();
        for (idx, cid) in [&conv_1, &conv_2].into_iter().enumerate() {
            service
                .create(
                    cid.clone(),
                    ConversationCaller {
                        organization_id: org_b.clone(),
                        principal_id: PrincipalId::new("owner").unwrap(),
                        surface_id: "panel".into(),
                        action_id: format!("create-{idx}"),
                        person: None,
                    },
                    RequestedConversation::default(),
                )
                .await
                .unwrap();
        }

        let apply = Arc::new(RecordingApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));

        let mut state = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock,
                policy,
                owner_phone_purpose: auth.clone(),
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(Arc::new(service));
        state.accounts.enterprise = Some(Arc::new(
            nessa_enterprise::link::application::LinkedOrganization {
                link,
                registry: auth,
                fence: Arc::new(NoopFence),
                codec: None,
                connector: None,
                admin_relay: std::sync::RwLock::new(None),
                policy: None,
            },
        ));
        state.accounts.visitor = Some(Arc::new(VisitorRuntime {
            roster,
            offers: offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        }));

        let grant_1: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-g1",
            "method": "share.grant",
            "params": {
                "requestId": "g1",
                "resource": { "kind": "conversation", "id": conv_1.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state, &session, None, grant_1).await);

        let revoke_1: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-r1",
            "method": "share.revoke",
            "params": {
                "requestId": "r1",
                "resource": { "kind": "conversation", "id": conv_1.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
            },
        }))
        .unwrap();
        let grant_2: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-g2",
            "method": "share.grant",
            "params": {
                "requestId": "g2",
                "resource": { "kind": "conversation", "id": conv_2.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();

        let (r_resp, g_resp) = tokio::join!(
            dispatch(&state, &session, None, revoke_1),
            dispatch(&state, &session, None, grant_2),
        );
        assert_ok_response(r_resp);
        assert_ok_response(g_resp);

        let share_subject = ShareSubject::Person(kai);
        assert!(
            offers.get(&share_subject).is_some_and(|entry| entry.live),
            "concurrent revoke of conv_1 and grant of conv_2 must leave a live enterprise offer"
        );
    }

    #[tokio::test]
    async fn restore_enterprise_offers_rebuilds_live_offers_preserving_revision_fences_and_admits_visitors(
    ) {
        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([5u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([11u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([12u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());
        let window_identity =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([13u8; 32]))).unwrap();
        let window_key = window_identity.device_key();

        let existing_revision = 5u64;
        let view = EnterpriseView::new(ViewParts {
            enterprise: enterprise_id.clone(),
            name: EnterpriseName::new("Acme").unwrap(),
            of_one: false,
            organization: org_b.clone(),
            revision: Revision::new(3).unwrap(),
            issued_at_ms: now_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer: Issuer::new("https://idp.example").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            directory_caught_up: true,
            policy: OrgPolicy::OPEN,
            orgs: vec![
                OrgEntry {
                    organization: org_a.clone(),
                    name: OrgName::new("Org A").unwrap(),
                    keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                    state: OrgState::Joined,
                    effective_policy: OrgPolicy::OPEN,
                },
                OrgEntry {
                    organization: org_b.clone(),
                    name: OrgName::new("Org B").unwrap(),
                    keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                    origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                    state: OrgState::Joined,
                    effective_policy: OrgPolicy::OPEN,
                },
            ],
            people: vec![ViewPerson::from_parts(
                kai.clone(),
                BTreeSet::new(),
                None,
                nessa_auth::domain::PersonName::new("Kai").unwrap(),
                Standing::Active,
                None,
                Revision::new(1).unwrap(),
            )],
            memberships: BTreeSet::from([Membership {
                person: kai.clone(),
                organization: org_a.clone(),
            }]),
            carried: BTreeSet::new(),
            admins: BTreeSet::new(),
            teams: Vec::new(),
            team_members: Vec::new(),
            offers: BTreeSet::from([nessa_enterprise::domain::ViewOffer {
                resource_org: org_b.clone(),
                subject: share_subject.clone(),
                offer_revision: existing_revision,
            }]),
            recovery: None,
            authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        let signed_view = authority.sign_view(view).unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let _ = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(904).to_string()).unwrap();
        let owner_caller = ConversationCaller {
            organization_id: org_b.clone(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "panel".into(),
            action_id: "create".into(),
            person: None,
        };
        service
            .create(
                conv_id.clone(),
                owner_caller.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let qualified = org_qualified(&org_a, kai.as_str()).unwrap();
        let _ = service
            .share_change(
                &ConversationCaller {
                    action_id: "grant-before-restart".into(),
                    ..owner_caller
                },
                ShareAsk {
                    kind: SharedKind::Conversation,
                    id: conv_id.to_string(),
                    subject: OwnerRef::Person(PrincipalId::new(qualified).unwrap()),
                    transition: ResourceShareTransition::Grant {
                        role: ShareRole::Use,
                        ends_at_ms: None,
                    },
                    expected_revision: None,
                    enterprise_subject: true,
                },
                now_ms,
                async { Ok(true) },
            )
            .await
            .unwrap();

        let apply = Arc::new(RecordingApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        };

        let fresh_offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let fresh_roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: fresh_offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let fresh_visitor_rt = VisitorRuntime {
            roster: fresh_roster.clone(),
            offers: fresh_offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        };

        restore_enterprise_offers(&service, &org_b, &linked, &fresh_visitor_rt, now_ms).await;

        let restored = fresh_offers
            .get(&share_subject)
            .expect("restored offer must exist after restart");
        assert!(restored.live, "restored offer must be live");
        assert!(
            restored.revision >= existing_revision,
            "restored offer must preserve existing revision fence (got {}, expected >= {})",
            restored.revision,
            existing_revision
        );
        assert!(
            !restored.admits(existing_revision - 1),
            "older revision below restored fence must be rejected"
        );
        assert!(
            restored.admits(restored.revision),
            "current restored revision must be admitted"
        );

        let stmt = nessa_auth::domain::org_statement::OrgStatement::new(
            org_a.clone(),
            org_a_key,
            now_ms,
            now_ms + nessa_auth::domain::org_statement::MAX_SESSION_LIFE_MS,
            nessa_auth::domain::org_statement::StatementBody::VisitorSession {
                person: PrincipalId::new(kai.as_str()).unwrap(),
                window_key,
                toward: org_b.clone(),
                enterprise: enterprise_id.as_str().to_owned(),
                view_revision: 3,
                registry_revision: 1,
                groups: Vec::new(),
            },
        )
        .unwrap();
        let sealed = nessa_auth::adapters::org_statement::seal(&stmt, &org_a_signer).unwrap();
        let verified = nessa_auth::adapters::org_statement::open(&sealed).unwrap();

        let old_rev_result = fresh_roster
            .admit(
                &verified,
                &window_key,
                share_subject.clone(),
                existing_revision - 1,
                true,
            )
            .await;
        assert!(
            matches!(
                old_rev_result,
                Err(nessa_enterprise::link::visitor::VisitorAdmitError::Refused(ref code))
                    if code == "withdrawn_since_dial"
            ),
            "dialing older revision must be refused after restart"
        );

        let admitted = fresh_roster
            .admit(
                &verified,
                &window_key,
                share_subject,
                restored.revision,
                true,
            )
            .await;
        assert!(
            admitted.is_ok(),
            "visitor must be admitted after warm-up without a new share.grant, got {admitted:?}"
        );
    }

    #[tokio::test]
    async fn restore_enterprise_offers_waits_for_first_view_and_preserves_higher_authority_revision(
    ) {
        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([6u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([21u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([22u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());
        let window_identity =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([23u8; 32]))).unwrap();
        let window_key = window_identity.device_key();

        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        assert!(view_cache.held().is_none());

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth =
            Arc::new(LocalCredentialStore::open(&auth_root, "credentials.json", policy).unwrap());
        let _ = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(905).to_string()).unwrap();
        let owner_caller = ConversationCaller {
            organization_id: org_b.clone(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "panel".into(),
            action_id: "create".into(),
            person: None,
        };
        service
            .create(
                conv_id.clone(),
                owner_caller.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let qualified = org_qualified(&org_a, kai.as_str()).unwrap();
        let _ = service
            .share_change(
                &ConversationCaller {
                    action_id: "grant-before-view".into(),
                    ..owner_caller
                },
                ShareAsk {
                    kind: SharedKind::Conversation,
                    id: conv_id.to_string(),
                    subject: OwnerRef::Person(PrincipalId::new(qualified).unwrap()),
                    transition: ResourceShareTransition::Grant {
                        role: ShareRole::Use,
                        ends_at_ms: None,
                    },
                    expected_revision: None,
                    enterprise_subject: true,
                },
                now_ms,
                async { Ok(true) },
            )
            .await
            .unwrap();

        let apply = Arc::new(RecordingApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        };
        let fresh_offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let fresh_roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: fresh_offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let fresh_visitor_rt = VisitorRuntime {
            roster: fresh_roster.clone(),
            offers: fresh_offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        };

        restore_enterprise_offers(&service, &org_b, &linked, &fresh_visitor_rt, now_ms).await;
        assert!(
            fresh_offers.get(&share_subject).is_none(),
            "restore must not seed revision = 1 before a signed view is held"
        );
        assert_eq!(apply.offers.load(Ordering::SeqCst), 0);

        let signed_view = authority
            .sign_view(EnterpriseView::new(ViewParts {
                enterprise: enterprise_id.clone(),
                name: EnterpriseName::new("Acme").unwrap(),
                of_one: false,
                organization: org_b.clone(),
                revision: Revision::new(3).unwrap(),
                issued_at_ms: now_ms,
                max_age_ms: DEFAULT_MAX_AGE_MS,
                identity: IdentitySource {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    membership: MembershipSource::TokenClaim,
                },
                directory_caught_up: true,
                policy: OrgPolicy::OPEN,
                orgs: vec![
                    OrgEntry {
                        organization: org_a.clone(),
                        name: OrgName::new("Org A").unwrap(),
                        keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                    OrgEntry {
                        organization: org_b.clone(),
                        name: OrgName::new("Org B").unwrap(),
                        keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                ],
                people: vec![ViewPerson::from_parts(
                    kai.clone(),
                    BTreeSet::new(),
                    None,
                    nessa_auth::domain::PersonName::new("Kai").unwrap(),
                    Standing::Active,
                    None,
                    Revision::new(1).unwrap(),
                )],
                memberships: BTreeSet::from([Membership {
                    person: kai.clone(),
                    organization: org_a.clone(),
                }]),
                carried: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: Vec::new(),
                team_members: Vec::new(),
                offers: BTreeSet::from([nessa_enterprise::domain::ViewOffer {
                    resource_org: org_b.clone(),
                    subject: share_subject.clone(),
                    offer_revision: 5,
                }]),
                recovery: None,
                authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                invites: Vec::new(),
            }))
            .unwrap();
        let _ = view_cache.offer(&signed_view);

        restore_enterprise_offers(&service, &org_b, &linked, &fresh_visitor_rt, now_ms).await;
        let restored = fresh_offers
            .get(&share_subject)
            .expect("offer must be restored once view arrives");
        assert_eq!(restored.revision, 5);
        assert!(restored.live);
        assert_eq!(restored.mark, 4);
        for old_rev in 1..=4 {
            assert!(!restored.admits(old_rev));
        }
        assert!(restored.admits(5));

        let stmt = nessa_auth::domain::org_statement::OrgStatement::new(
            org_a.clone(),
            org_a_key,
            now_ms,
            now_ms + nessa_auth::domain::org_statement::MAX_SESSION_LIFE_MS,
            nessa_auth::domain::org_statement::StatementBody::VisitorSession {
                person: PrincipalId::new(kai.as_str()).unwrap(),
                window_key,
                toward: org_b.clone(),
                enterprise: enterprise_id.as_str().to_owned(),
                view_revision: 3,
                registry_revision: 1,
                groups: Vec::new(),
            },
        )
        .unwrap();
        let sealed = nessa_auth::adapters::org_statement::seal(&stmt, &org_a_signer).unwrap();
        let verified = nessa_auth::adapters::org_statement::open(&sealed).unwrap();
        for old_rev in 1..=4 {
            let refused = fresh_roster
                .admit(&verified, &window_key, share_subject.clone(), old_rev, true)
                .await;
            assert!(
                matches!(
                    refused,
                    Err(nessa_enterprise::link::visitor::VisitorAdmitError::Refused(ref code))
                        if code == "withdrawn_since_dial"
                ),
                "dialing {old_rev} must be refused, got {refused:?}"
            );
        }
        let admitted = fresh_roster
            .admit(&verified, &window_key, share_subject, 5, true)
            .await;
        assert!(admitted.is_ok(), "dialing 5 must succeed, got {admitted:?}");
    }

    #[tokio::test]
    async fn restore_enterprise_offers_does_not_bump_live_mark_when_sqlite_sequence_exceeds_view_rev(
    ) {
        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([7u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([31u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([32u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());
        let window_identity =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([33u8; 32]))).unwrap();
        let window_key = window_identity.device_key();

        let signed_view = authority
            .sign_view(EnterpriseView::new(ViewParts {
                enterprise: enterprise_id.clone(),
                name: EnterpriseName::new("Acme").unwrap(),
                of_one: false,
                organization: org_b.clone(),
                revision: Revision::new(2).unwrap(),
                issued_at_ms: now_ms,
                max_age_ms: DEFAULT_MAX_AGE_MS,
                identity: IdentitySource {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    membership: MembershipSource::TokenClaim,
                },
                directory_caught_up: true,
                policy: OrgPolicy::OPEN,
                orgs: vec![
                    OrgEntry {
                        organization: org_a.clone(),
                        name: OrgName::new("Org A").unwrap(),
                        keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                    OrgEntry {
                        organization: org_b.clone(),
                        name: OrgName::new("Org B").unwrap(),
                        keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                ],
                people: vec![ViewPerson::from_parts(
                    kai.clone(),
                    BTreeSet::new(),
                    None,
                    nessa_auth::domain::PersonName::new("Kai").unwrap(),
                    Standing::Active,
                    None,
                    Revision::new(1).unwrap(),
                )],
                memberships: BTreeSet::from([Membership {
                    person: kai.clone(),
                    organization: org_a.clone(),
                }]),
                carried: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: Vec::new(),
                team_members: Vec::new(),
                offers: BTreeSet::from([nessa_enterprise::domain::ViewOffer {
                    resource_org: org_b.clone(),
                    subject: share_subject.clone(),
                    offer_revision: 1,
                }]),
                recovery: None,
                authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                invites: Vec::new(),
            }))
            .unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth =
            Arc::new(LocalCredentialStore::open(&auth_root, "credentials.json", policy).unwrap());
        let _ = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let qualified = org_qualified(&org_a, kai.as_str()).unwrap();
        for idx in 0..3u128 {
            let cid = ConversationId::new(&uuid::Uuid::from_u128(910 + idx).to_string()).unwrap();
            let owner_caller = ConversationCaller {
                organization_id: org_b.clone(),
                principal_id: PrincipalId::new("owner").unwrap(),
                surface_id: "panel".into(),
                action_id: format!("create-{idx}"),
                person: None,
            };
            service
                .create(
                    cid.clone(),
                    owner_caller.clone(),
                    RequestedConversation::default(),
                )
                .await
                .unwrap();
            let _ = service
                .share_change(
                    &ConversationCaller {
                        action_id: format!("grant-{idx}"),
                        ..owner_caller
                    },
                    ShareAsk {
                        kind: SharedKind::Conversation,
                        id: cid.to_string(),
                        subject: OwnerRef::Person(PrincipalId::new(qualified.clone()).unwrap()),
                        transition: ResourceShareTransition::Grant {
                            role: ShareRole::Use,
                            ends_at_ms: None,
                        },
                        expected_revision: None,
                        enterprise_subject: true,
                    },
                    now_ms,
                    async { Ok(true) },
                )
                .await
                .unwrap();
        }

        let apply = Arc::new(RecordingApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        };
        let fresh_offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let fresh_roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: fresh_offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let fresh_visitor_rt = VisitorRuntime {
            roster: fresh_roster.clone(),
            offers: fresh_offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        };

        restore_enterprise_offers(&service, &org_b, &linked, &fresh_visitor_rt, now_ms).await;
        let restored = fresh_offers
            .get(&share_subject)
            .expect("live offer must exist");
        assert_eq!(restored.revision, 1);
        assert_eq!(restored.mark, 0);
        assert!(restored.live);
        assert!(restored.admits(1));
        assert_eq!(apply.offers.load(Ordering::SeqCst), 0);

        let stmt = nessa_auth::domain::org_statement::OrgStatement::new(
            org_a.clone(),
            org_a_key,
            now_ms,
            now_ms + nessa_auth::domain::org_statement::MAX_SESSION_LIFE_MS,
            nessa_auth::domain::org_statement::StatementBody::VisitorSession {
                person: PrincipalId::new(kai.as_str()).unwrap(),
                window_key,
                toward: org_b.clone(),
                enterprise: enterprise_id.as_str().to_owned(),
                view_revision: 2,
                registry_revision: 1,
                groups: Vec::new(),
            },
        )
        .unwrap();
        let sealed = nessa_auth::adapters::org_statement::seal(&stmt, &org_a_signer).unwrap();
        let verified = nessa_auth::adapters::org_statement::open(&sealed).unwrap();
        let admitted = fresh_roster
            .admit(&verified, &window_key, share_subject, 1, true)
            .await;
        assert!(
            admitted.is_ok(),
            "dialing valid view revision 1 must succeed without mark bump, got {admitted:?}"
        );
    }

    #[tokio::test]
    async fn post_restart_regrant_of_previously_withdrawn_subject_exceeds_prior_revision() {
        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org_a").unwrap();
        let org_b = OrganizationId::new("org_b").unwrap();
        let kai = PersonId::from_random([8u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([41u8; 32]))).unwrap(),
        );
        let signer_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(signer.as_ref());
        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let signed_view = authority
            .sign_view(EnterpriseView::new(ViewParts {
                enterprise: enterprise_id,
                name: EnterpriseName::new("Acme").unwrap(),
                of_one: false,
                organization: org_b.clone(),
                revision: Revision::FIRST,
                issued_at_ms: now_ms,
                max_age_ms: DEFAULT_MAX_AGE_MS,
                identity: IdentitySource {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    membership: MembershipSource::TokenClaim,
                },
                directory_caught_up: true,
                policy: OrgPolicy::OPEN,
                orgs: vec![
                    OrgEntry {
                        organization: org_b.clone(),
                        name: OrgName::new("Org B").unwrap(),
                        state: OrgState::Joined,
                        keys: OrgKeys::new(vec![signer_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                        effective_policy: OrgPolicy::OPEN,
                    },
                    OrgEntry {
                        organization: org_a.clone(),
                        name: OrgName::new("Org A").unwrap(),
                        state: OrgState::Joined,
                        keys: OrgKeys::new(vec![DeviceKey::new([2u8; 32])]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                        effective_policy: OrgPolicy::OPEN,
                    },
                ],
                people: vec![ViewPerson::from_parts(
                    kai.clone(),
                    BTreeSet::from([Binding {
                        issuer: Issuer::new("https://idp.example").unwrap(),
                        client: ClientId::new("client-1").unwrap(),
                        subject: Subject::new("kai-sub").unwrap(),
                    }]),
                    None,
                    nessa_auth::domain::PersonName::new("Kai").unwrap(),
                    Standing::Active,
                    None,
                    Revision::FIRST,
                )],
                memberships: BTreeSet::from([Membership {
                    person: kai.clone(),
                    organization: org_a.clone(),
                }]),
                carried: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: Vec::new(),
                team_members: Vec::new(),
                offers: BTreeSet::new(),
                recovery: None,
                authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                invites: Vec::new(),
            }))
            .unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let bootstrap = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&bootstrap.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(920).to_string()).unwrap();
        service
            .create(
                conv_id.clone(),
                ConversationCaller {
                    organization_id: org_b.clone(),
                    principal_id: PrincipalId::new("owner").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let shared_service = Arc::new(service);

        let apply_before = Arc::new(RecordingApply::new());
        let link_before = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply_before.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let offers_before = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster_before = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: offers_before.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));

        let mut state_before = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock: clock.clone(),
                policy: policy.clone(),
                owner_phone_purpose: auth.clone(),
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(shared_service.clone());
        state_before.accounts.enterprise = Some(Arc::new(
            nessa_enterprise::link::application::LinkedOrganization {
                link: link_before,
                registry: auth.clone(),
                fence: Arc::new(NoopFence),
                codec: None,
                connector: None,
                admin_relay: std::sync::RwLock::new(None),
                policy: None,
            },
        ));
        state_before.accounts.visitor = Some(Arc::new(VisitorRuntime {
            roster: roster_before,
            offers: offers_before,
            policy: visitor_policy.clone(),
            origin: "https://b.example".to_owned(),
            statement_signer: signer.clone(),
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        }));

        let grant_1: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-g1",
            "method": "share.grant",
            "params": {
                "requestId": "r1",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state_before, &session, None, grant_1).await);
        assert_eq!(apply_before.last_offer_revision.load(Ordering::SeqCst), 1);

        let revoke_1: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-r1",
            "method": "share.revoke",
            "params": {
                "requestId": "r2",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state_before, &session, None, revoke_1).await);
        assert_eq!(apply_before.withdraws.load(Ordering::SeqCst), 1);

        let apply_after = Arc::new(RecordingApply::new());
        let link_after = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply_after.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked_after = Arc::new(nessa_enterprise::link::application::LinkedOrganization {
            link: link_after,
            registry: auth.clone(),
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        });
        let offers_after = Arc::new(OfferLedger::new());
        let roster_after = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: offers_after.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_after = Arc::new(VisitorRuntime {
            roster: roster_after,
            offers: offers_after.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        });

        restore_enterprise_offers(
            &shared_service,
            &org_b,
            &linked_after,
            &visitor_after,
            now_ms,
        )
        .await;

        let mut state_after = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock,
                policy,
                owner_phone_purpose: auth,
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(shared_service);
        state_after.accounts.enterprise = Some(linked_after);
        state_after.accounts.visitor = Some(visitor_after);

        let regrant: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-g2",
            "method": "share.grant",
            "params": {
                "requestId": "r3",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state_after, &session, None, regrant).await);

        let published_rev = apply_after.last_offer_revision.load(Ordering::SeqCst);
        assert!(
            published_rev > 1,
            "post-restart re-grant must publish revision > 1, got {published_rev}"
        );
        let entry = offers_after
            .get(&share_subject)
            .expect("re-granted offer must exist");
        assert!(entry.live);
        assert_eq!(entry.revision, published_rev);
        assert!(!entry.admits(1));
        assert!(entry.admits(published_rev));
    }

    #[tokio::test]
    async fn restore_enterprise_offers_retries_unconfirmed_publish_until_authority_confirms() {
        struct FlakyOfferApply {
            fail_first_offer: AtomicBool,
            fail_first_withdraw: AtomicBool,
            offer_attempts: std::sync::Mutex<Vec<u64>>,
            offer_commits: AtomicUsize,
            withdraw_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_commits: AtomicUsize,
        }

        impl FlakyOfferApply {
            fn new() -> Self {
                Self {
                    fail_first_offer: AtomicBool::new(true),
                    fail_first_withdraw: AtomicBool::new(true),
                    offer_attempts: std::sync::Mutex::new(Vec::new()),
                    offer_commits: AtomicUsize::new(0),
                    withdraw_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_commits: AtomicUsize::new(0),
                }
            }
        }

        #[async_trait::async_trait]
        impl AuthorityApply for FlakyOfferApply {
            async fn apply(&self, _organization: &OrganizationId, change: Change) -> ApplyAnswer {
                match change {
                    Change::Offer { offer_revision, .. } => {
                        self.offer_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        if self.fail_first_offer.swap(false, Ordering::SeqCst) {
                            return ApplyAnswer::Unreachable;
                        }
                        self.offer_commits.fetch_add(1, Ordering::SeqCst);
                        ApplyAnswer::Committed
                    }
                    Change::WithdrawOffer { offer_revision, .. } => {
                        self.withdraw_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        if self.fail_first_withdraw.swap(false, Ordering::SeqCst) {
                            return ApplyAnswer::Unreachable;
                        }
                        self.withdraw_commits.fetch_add(1, Ordering::SeqCst);
                        ApplyAnswer::Committed
                    }
                    _ => ApplyAnswer::Committed,
                }
            }

            async fn bind(
                &self,
                _organization: &OrganizationId,
                _binding: Binding,
                _email: Option<nessa_enterprise::domain::VerifiedEmail>,
                _display_name: nessa_auth::domain::PersonName,
            ) -> OrgBindAnswer {
                OrgBindAnswer::Unreachable
            }
        }

        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([9u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([51u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([52u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());

        let make_view = |rev: u64, offers: BTreeSet<nessa_enterprise::domain::ViewOffer>| {
            authority
                .sign_view(EnterpriseView::new(ViewParts {
                    enterprise: enterprise_id.clone(),
                    name: EnterpriseName::new("Acme").unwrap(),
                    of_one: false,
                    organization: org_b.clone(),
                    revision: Revision::new(rev).unwrap(),
                    issued_at_ms: now_ms,
                    max_age_ms: DEFAULT_MAX_AGE_MS,
                    identity: IdentitySource {
                        issuer: Issuer::new("https://idp.example").unwrap(),
                        client: ClientId::new("client-1").unwrap(),
                        membership: MembershipSource::TokenClaim,
                    },
                    directory_caught_up: true,
                    policy: OrgPolicy::OPEN,
                    orgs: vec![
                        OrgEntry {
                            organization: org_a.clone(),
                            name: OrgName::new("Org A").unwrap(),
                            keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                            origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                            state: OrgState::Joined,
                            effective_policy: OrgPolicy::OPEN,
                        },
                        OrgEntry {
                            organization: org_b.clone(),
                            name: OrgName::new("Org B").unwrap(),
                            keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                            origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                            state: OrgState::Joined,
                            effective_policy: OrgPolicy::OPEN,
                        },
                    ],
                    people: vec![ViewPerson::from_parts(
                        kai.clone(),
                        BTreeSet::new(),
                        None,
                        nessa_auth::domain::PersonName::new("Kai").unwrap(),
                        Standing::Active,
                        None,
                        Revision::FIRST,
                    )],
                    memberships: BTreeSet::from([Membership {
                        person: kai.clone(),
                        organization: org_a.clone(),
                    }]),
                    carried: BTreeSet::new(),
                    admins: BTreeSet::new(),
                    teams: Vec::new(),
                    team_members: Vec::new(),
                    offers,
                    recovery: None,
                    authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                    invites: Vec::new(),
                }))
                .unwrap()
        };

        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&make_view(1, BTreeSet::new()));

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth =
            Arc::new(LocalCredentialStore::open(&auth_root, "credentials.json", policy).unwrap());
        let _ = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);

        let cid = ConversationId::new(&uuid::Uuid::from_u128(950).to_string()).unwrap();
        let owner_caller = ConversationCaller {
            organization_id: org_b.clone(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "panel".into(),
            action_id: "create-1".into(),
            person: None,
        };
        service
            .create(
                cid.clone(),
                owner_caller.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let qualified = org_qualified(&org_a, kai.as_str()).unwrap();
        let _ = service
            .share_change(
                &ConversationCaller {
                    action_id: "grant-1".into(),
                    ..owner_caller.clone()
                },
                ShareAsk {
                    kind: SharedKind::Conversation,
                    id: cid.to_string(),
                    subject: OwnerRef::Person(PrincipalId::new(qualified.clone()).unwrap()),
                    transition: ResourceShareTransition::Grant {
                        role: ShareRole::Use,
                        ends_at_ms: None,
                    },
                    expected_revision: None,
                    enterprise_subject: true,
                },
                now_ms,
                async { Ok(true) },
            )
            .await
            .unwrap();

        let apply = Arc::new(FlakyOfferApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        };
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock,
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_rt = VisitorRuntime {
            roster,
            offers: offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        };

        let pending_1 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(pending_1, "Unreachable offer publish must request retry");
        let entry_1 = offers.get(&share_subject).expect("offer must exist");
        assert!(entry_1.live);
        assert_eq!(entry_1.revision, 1);
        assert_eq!(entry_1.mark, 0);
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1]);
        assert_eq!(apply.offer_commits.load(Ordering::SeqCst), 0);

        let pending_2 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_2, "committed retry must clear pending_retry flag");
        let entry_2 = offers.get(&share_subject).expect("offer must exist");
        assert_eq!(entry_2, entry_1, "retry must not bump revision or mark");
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1, 1]);
        assert_eq!(apply.offer_commits.load(Ordering::SeqCst), 1);

        let _ = view_cache.offer(&make_view(
            2,
            BTreeSet::from([nessa_enterprise::domain::ViewOffer {
                resource_org: org_b.clone(),
                subject: share_subject.clone(),
                offer_revision: 1,
            }]),
        ));
        let pending_3 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_3);
        assert_eq!(
            *apply.offer_attempts.lock().unwrap(),
            vec![1, 1],
            "confirmed view must not re-publish"
        );

        let _ = service
            .share_change(
                &ConversationCaller {
                    action_id: "revoke-1".into(),
                    ..owner_caller
                },
                ShareAsk {
                    kind: SharedKind::Conversation,
                    id: cid.to_string(),
                    subject: OwnerRef::Person(PrincipalId::new(qualified).unwrap()),
                    transition: ResourceShareTransition::Revoke,
                    expected_revision: None,
                    enterprise_subject: true,
                },
                now_ms,
                async { Ok(true) },
            )
            .await
            .unwrap();

        let withdraw_pending_1 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(
            withdraw_pending_1,
            "Unreachable withdraw_offer must request retry"
        );
        let withdrawn_entry = offers.get(&share_subject).expect("withdrawn entry kept");
        assert!(!withdrawn_entry.live);
        assert_eq!(withdrawn_entry.revision, 2);
        assert_eq!(withdrawn_entry.mark, 2);
        assert_eq!(*apply.withdraw_attempts.lock().unwrap(), vec![1]);
        assert_eq!(apply.withdraw_commits.load(Ordering::SeqCst), 0);

        let withdraw_pending_2 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!withdraw_pending_2);
        assert_eq!(*apply.withdraw_attempts.lock().unwrap(), vec![1, 2]);
        assert_eq!(apply.withdraw_commits.load(Ordering::SeqCst), 1);

        let _ = view_cache.offer(&make_view(3, BTreeSet::new()));
        let withdraw_pending_3 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!withdraw_pending_3);
        assert_eq!(
            *apply.withdraw_attempts.lock().unwrap(),
            vec![1, 2],
            "confirmed withdrawal view must not re-withdraw"
        );
    }

    #[tokio::test]
    async fn unconfirmed_revoke_retries_even_when_resource_view_omits_offer() {
        struct ToggleWithdrawApply {
            fail_withdraw: AtomicBool,
            offer_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_commits: AtomicUsize,
        }

        impl ToggleWithdrawApply {
            fn new() -> Self {
                Self {
                    fail_withdraw: AtomicBool::new(false),
                    offer_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_commits: AtomicUsize::new(0),
                }
            }
        }

        #[async_trait::async_trait]
        impl AuthorityApply for ToggleWithdrawApply {
            async fn apply(&self, _organization: &OrganizationId, change: Change) -> ApplyAnswer {
                match change {
                    Change::Offer { offer_revision, .. } => {
                        self.offer_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        ApplyAnswer::Committed
                    }
                    Change::WithdrawOffer { offer_revision, .. } => {
                        self.withdraw_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        if self.fail_withdraw.load(Ordering::SeqCst) {
                            return ApplyAnswer::Unreachable;
                        }
                        self.withdraw_commits.fetch_add(1, Ordering::SeqCst);
                        ApplyAnswer::Committed
                    }
                    _ => ApplyAnswer::Committed,
                }
            }

            async fn bind(
                &self,
                _organization: &OrganizationId,
                _binding: Binding,
                _email: Option<nessa_enterprise::domain::VerifiedEmail>,
                _display_name: nessa_auth::domain::PersonName,
            ) -> OrgBindAnswer {
                OrgBindAnswer::Unreachable
            }
        }

        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([10u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([61u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([62u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());

        let signed_view = authority
            .sign_view(EnterpriseView::new(ViewParts {
                enterprise: enterprise_id.clone(),
                name: EnterpriseName::new("Acme").unwrap(),
                of_one: false,
                organization: org_b.clone(),
                revision: Revision::new(1).unwrap(),
                issued_at_ms: now_ms,
                max_age_ms: DEFAULT_MAX_AGE_MS,
                identity: IdentitySource {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    membership: MembershipSource::TokenClaim,
                },
                directory_caught_up: true,
                policy: OrgPolicy::OPEN,
                orgs: vec![
                    OrgEntry {
                        organization: org_a.clone(),
                        name: OrgName::new("Org A").unwrap(),
                        keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                    OrgEntry {
                        organization: org_b.clone(),
                        name: OrgName::new("Org B").unwrap(),
                        keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                ],
                people: vec![ViewPerson::from_parts(
                    kai.clone(),
                    BTreeSet::new(),
                    None,
                    nessa_auth::domain::PersonName::new("Kai").unwrap(),
                    Standing::Active,
                    None,
                    Revision::FIRST,
                )],
                memberships: BTreeSet::from([Membership {
                    person: kai.clone(),
                    organization: org_a.clone(),
                }]),
                carried: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: Vec::new(),
                team_members: Vec::new(),
                offers: BTreeSet::new(),
                recovery: None,
                authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                invites: Vec::new(),
            }))
            .unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let issued = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(960).to_string()).unwrap();
        service
            .create(
                conv_id.clone(),
                ConversationCaller {
                    organization_id: org_b.clone(),
                    principal_id: PrincipalId::new("owner").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let service = Arc::new(service);

        let apply = Arc::new(ToggleWithdrawApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = Arc::new(nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth.clone(),
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        });
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_rt = Arc::new(VisitorRuntime {
            roster,
            offers: offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        });

        let mut state = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock,
                policy,
                owner_phone_purpose: auth,
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(service.clone());
        state.accounts.enterprise = Some(linked.clone());
        state.accounts.visitor = Some(visitor_rt.clone());

        let grant_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-grant",
            "method": "share.grant",
            "params": {
                "requestId": "r1",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state, &session, None, grant_frame).await);
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1]);

        apply.fail_withdraw.store(true, Ordering::SeqCst);
        let revoke_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-revoke",
            "method": "share.revoke",
            "params": {
                "requestId": "r2",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state, &session, None, revoke_frame).await);
        assert!(
            offers.get(&share_subject).is_some_and(|entry| !entry.live),
            "revoke must mark ledger entry non-live"
        );
        assert_eq!(*apply.withdraw_attempts.lock().unwrap(), vec![1]);
        assert_eq!(apply.withdraw_commits.load(Ordering::SeqCst), 0);

        let pending_1 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(
            pending_1,
            "unconfirmed revoke must retry even when B's view omits A-only offers"
        );
        assert_eq!(apply.withdraw_attempts.lock().unwrap().len(), 2);
        assert_eq!(apply.withdraw_commits.load(Ordering::SeqCst), 0);

        apply.fail_withdraw.store(false, Ordering::SeqCst);
        let pending_2 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_2, "committed retry must clear pending_retry");
        assert_eq!(apply.withdraw_attempts.lock().unwrap().len(), 3);
        assert_eq!(apply.withdraw_commits.load(Ordering::SeqCst), 1);

        let pending_3 =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_3);
        assert_eq!(
            apply.withdraw_attempts.lock().unwrap().len(),
            3,
            "confirmed withdrawal must not re-send on subsequent reconcile"
        );
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1]);
    }

    #[tokio::test]
    async fn rejoin_advances_retained_offer_revisions_past_leave_tombstones() {
        struct RecordingOfferApply {
            offer_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_attempts: std::sync::Mutex<Vec<u64>>,
        }

        impl RecordingOfferApply {
            fn new() -> Self {
                Self {
                    offer_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_attempts: std::sync::Mutex::new(Vec::new()),
                }
            }
        }

        #[async_trait::async_trait]
        impl AuthorityApply for RecordingOfferApply {
            async fn apply(&self, _organization: &OrganizationId, change: Change) -> ApplyAnswer {
                match change {
                    Change::Offer { offer_revision, .. } => {
                        self.offer_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        ApplyAnswer::Committed
                    }
                    Change::WithdrawOffer { offer_revision, .. } => {
                        self.withdraw_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        ApplyAnswer::Committed
                    }
                    _ => ApplyAnswer::Committed,
                }
            }

            async fn bind(
                &self,
                _organization: &OrganizationId,
                _binding: Binding,
                _email: Option<nessa_enterprise::domain::VerifiedEmail>,
                _display_name: nessa_auth::domain::PersonName,
            ) -> OrgBindAnswer {
                OrgBindAnswer::Unreachable
            }
        }

        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([11u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([71u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([72u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());

        let make_view = |rev: u64, org_b_state: OrgState| {
            authority
                .sign_view(EnterpriseView::new(ViewParts {
                    enterprise: enterprise_id.clone(),
                    name: EnterpriseName::new("Acme").unwrap(),
                    of_one: false,
                    organization: org_b.clone(),
                    revision: Revision::new(rev).unwrap(),
                    issued_at_ms: now_ms,
                    max_age_ms: DEFAULT_MAX_AGE_MS,
                    identity: IdentitySource {
                        issuer: Issuer::new("https://idp.example").unwrap(),
                        client: ClientId::new("client-1").unwrap(),
                        membership: MembershipSource::TokenClaim,
                    },
                    directory_caught_up: true,
                    policy: OrgPolicy::OPEN,
                    orgs: vec![
                        OrgEntry {
                            organization: org_a.clone(),
                            name: OrgName::new("Org A").unwrap(),
                            keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                            origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                            state: OrgState::Joined,
                            effective_policy: OrgPolicy::OPEN,
                        },
                        OrgEntry {
                            organization: org_b.clone(),
                            name: OrgName::new("Org B").unwrap(),
                            keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                            origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                            state: org_b_state,
                            effective_policy: OrgPolicy::OPEN,
                        },
                    ],
                    people: vec![ViewPerson::from_parts(
                        kai.clone(),
                        BTreeSet::new(),
                        None,
                        nessa_auth::domain::PersonName::new("Kai").unwrap(),
                        Standing::Active,
                        None,
                        Revision::FIRST,
                    )],
                    memberships: BTreeSet::from([Membership {
                        person: kai.clone(),
                        organization: org_a.clone(),
                    }]),
                    carried: BTreeSet::new(),
                    admins: BTreeSet::new(),
                    teams: Vec::new(),
                    team_members: Vec::new(),
                    offers: BTreeSet::new(),
                    recovery: None,
                    authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                    invites: Vec::new(),
                }))
                .unwrap()
        };

        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&make_view(1, OrgState::Joined));

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth =
            Arc::new(LocalCredentialStore::open(&auth_root, "credentials.json", policy).unwrap());
        let _ = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);

        let cid = ConversationId::new(&uuid::Uuid::from_u128(970).to_string()).unwrap();
        let owner_caller = ConversationCaller {
            organization_id: org_b.clone(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "panel".into(),
            action_id: "create-1".into(),
            person: None,
        };
        service
            .create(
                cid.clone(),
                owner_caller.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let qualified = org_qualified(&org_a, kai.as_str()).unwrap();
        let _ = service
            .share_change(
                &ConversationCaller {
                    action_id: "grant-1".into(),
                    ..owner_caller
                },
                ShareAsk {
                    kind: SharedKind::Conversation,
                    id: cid.to_string(),
                    subject: OwnerRef::Person(PrincipalId::new(qualified).unwrap()),
                    transition: ResourceShareTransition::Grant {
                        role: ShareRole::Use,
                        ends_at_ms: None,
                    },
                    expected_revision: None,
                    enterprise_subject: true,
                },
                now_ms,
                async { Ok(true) },
            )
            .await
            .unwrap();

        let apply = Arc::new(RecordingOfferApply::new());
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked = nessa_enterprise::link::application::LinkedOrganization {
            link,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        };
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: offers.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock,
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_rt = VisitorRuntime {
            roster,
            offers: offers.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        };

        let pending_initial =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_initial);
        let entry_initial = offers
            .get(&share_subject)
            .expect("initial offer must exist");
        assert!(entry_initial.live);
        assert_eq!(entry_initial.revision, 1);
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1]);

        let _ = view_cache.offer(&make_view(2, OrgState::Left));
        let pending_left =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_left);
        assert_eq!(
            *apply.offer_attempts.lock().unwrap(),
            vec![1],
            "unjoined org must not publish offers"
        );
        assert!(apply.withdraw_attempts.lock().unwrap().is_empty());

        let _ = view_cache.offer(&make_view(3, OrgState::Joined));
        let pending_rejoin =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_rejoin);
        let entry_rejoined = offers
            .get(&share_subject)
            .expect("rejoined offer must exist");
        assert!(entry_rejoined.live);
        assert_eq!(
            entry_rejoined.revision, 2,
            "rejoin must advance retained offer revision past leave tombstone"
        );
        assert_eq!(*apply.offer_attempts.lock().unwrap(), vec![1, 2]);
        assert!(apply.withdraw_attempts.lock().unwrap().is_empty());

        let pending_steady =
            restore_enterprise_offers(&service, &org_b, &linked, &visitor_rt, now_ms).await;
        assert!(!pending_steady);
        assert_eq!(
            *apply.offer_attempts.lock().unwrap(),
            vec![1, 2],
            "confirmed rejoin publish must not re-send"
        );
    }

    #[tokio::test]
    async fn restart_after_unconfirmed_revoke_retries_withdrawal_when_resource_view_omits_offer() {
        struct ToggleWithdrawApply {
            fail_withdraw: AtomicBool,
            offer_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_attempts: std::sync::Mutex<Vec<u64>>,
            withdraw_commits: AtomicU64,
        }

        impl ToggleWithdrawApply {
            fn new(fail_withdraw: bool) -> Self {
                Self {
                    fail_withdraw: AtomicBool::new(fail_withdraw),
                    offer_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_attempts: std::sync::Mutex::new(Vec::new()),
                    withdraw_commits: AtomicU64::new(0),
                }
            }
        }

        #[async_trait::async_trait]
        impl AuthorityApply for ToggleWithdrawApply {
            async fn apply(&self, _organization: &OrganizationId, change: Change) -> ApplyAnswer {
                match change {
                    Change::Offer { offer_revision, .. } => {
                        self.offer_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        ApplyAnswer::Committed
                    }
                    Change::WithdrawOffer { offer_revision, .. } => {
                        self.withdraw_attempts
                            .lock()
                            .unwrap()
                            .push(offer_revision.get());
                        if self.fail_withdraw.load(Ordering::SeqCst) {
                            return ApplyAnswer::Unreachable;
                        }
                        self.withdraw_commits.fetch_add(1, Ordering::SeqCst);
                        ApplyAnswer::Committed
                    }
                    _ => ApplyAnswer::Committed,
                }
            }

            async fn bind(
                &self,
                _organization: &OrganizationId,
                _binding: Binding,
                _email: Option<nessa_enterprise::domain::VerifiedEmail>,
                _display_name: nessa_auth::domain::PersonName,
            ) -> OrgBindAnswer {
                OrgBindAnswer::Unreachable
            }
        }

        let now_ms = 1_000_000u64;
        let clock = Arc::new(FixedClock(AtomicU64::new(now_ms)));
        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org-a").unwrap();
        let org_b = OrganizationId::new("org-b").unwrap();
        let kai = PersonId::from_random([12u8; 17]);
        let share_subject = ShareSubject::Person(kai.clone());

        let authority = AuthoritySigner::ephemeral("org_b").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_b.clone(), authority.key());
        let org_a_signer =
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([81u8; 32]))).unwrap();
        let org_a_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(&org_a_signer);
        let org_b_signer = Arc::new(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([82u8; 32]))).unwrap(),
        );
        let org_b_key =
            nessa_auth::adapters::org_statement::StatementSigner::public_key(org_b_signer.as_ref());

        let signed_view = authority
            .sign_view(EnterpriseView::new(ViewParts {
                enterprise: enterprise_id,
                name: EnterpriseName::new("Acme").unwrap(),
                of_one: false,
                organization: org_b.clone(),
                revision: Revision::new(1).unwrap(),
                issued_at_ms: now_ms,
                max_age_ms: DEFAULT_MAX_AGE_MS,
                identity: IdentitySource {
                    issuer: Issuer::new("https://idp.example").unwrap(),
                    client: ClientId::new("client-1").unwrap(),
                    membership: MembershipSource::TokenClaim,
                },
                directory_caught_up: true,
                policy: OrgPolicy::OPEN,
                orgs: vec![
                    OrgEntry {
                        organization: org_a.clone(),
                        name: OrgName::new("Org A").unwrap(),
                        keys: OrgKeys::new(vec![org_a_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                    OrgEntry {
                        organization: org_b.clone(),
                        name: OrgName::new("Org B").unwrap(),
                        keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                        origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                        state: OrgState::Joined,
                        effective_policy: OrgPolicy::OPEN,
                    },
                ],
                people: vec![ViewPerson::from_parts(
                    kai.clone(),
                    BTreeSet::new(),
                    None,
                    nessa_auth::domain::PersonName::new("Kai").unwrap(),
                    Standing::Active,
                    None,
                    Revision::FIRST,
                )],
                memberships: BTreeSet::from([Membership {
                    person: kai.clone(),
                    organization: org_a.clone(),
                }]),
                carried: BTreeSet::new(),
                admins: BTreeSet::new(),
                teams: Vec::new(),
                team_members: Vec::new(),
                offers: BTreeSet::new(),
                recovery: None,
                authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
                invites: Vec::new(),
            }))
            .unwrap();
        let view_cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = view_cache.offer(&signed_view);

        let dir = tempfile::tempdir().unwrap();
        let auth_root = dir.path().join("auth");
        nessa_local_storage::create_directory(&auth_root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&auth_root, "credentials.json", policy.clone()).unwrap(),
        );
        let issued = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_b.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Owner".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_b.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "machines.read".into(),
                    resource: ResourceDto {
                        organization_id: org_b.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let conv_dir = dir.path().join("conversations");
        nessa_local_storage::create_directory(&conv_dir).unwrap();
        let share_store = Arc::new(
            LocalConversationStore::open(&conv_dir.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let (service, _) = crate::conversation_test_support::fixture_with_policy(
            crate::conversation_test_support::access_policy(),
        );
        service.bind_org_links(share_store.clone());
        service.bind_resource_shares(share_store);
        let conv_id = ConversationId::new(&uuid::Uuid::from_u128(980).to_string()).unwrap();
        service
            .create(
                conv_id.clone(),
                ConversationCaller {
                    organization_id: org_b.clone(),
                    principal_id: PrincipalId::new("owner").unwrap(),
                    surface_id: "panel".into(),
                    action_id: "create".into(),
                    person: None,
                },
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let service = Arc::new(service);

        let apply_before = Arc::new(ToggleWithdrawApply::new(false));
        let link_before = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply_before.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked_before = Arc::new(nessa_enterprise::link::application::LinkedOrganization {
            link: link_before,
            registry: auth.clone(),
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        });
        let offers_before = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(CedarVisitorPolicy::new().unwrap());
        let roster_before = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: view_cache.clone(),
            offers: offers_before.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock: clock.clone(),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_before = Arc::new(VisitorRuntime {
            roster: roster_before,
            offers: offers_before.clone(),
            policy: visitor_policy.clone(),
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer.clone(),
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        });

        let mut state_before = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_b.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock: clock.clone(),
                policy,
                owner_phone_purpose: auth.clone(),
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        )
        .with_conversations(service.clone());
        state_before.accounts.enterprise = Some(linked_before);
        state_before.accounts.visitor = Some(visitor_before);

        let grant_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-grant",
            "method": "share.grant",
            "params": {
                "requestId": "r1",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
                "access": "use",
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state_before, &session, None, grant_frame).await);
        assert_eq!(*apply_before.offer_attempts.lock().unwrap(), vec![1]);

        apply_before.fail_withdraw.store(true, Ordering::SeqCst);
        let revoke_frame: RequestFrame = serde_json::from_value(json!({
            "type": "req",
            "id": "req-revoke",
            "method": "share.revoke",
            "params": {
                "requestId": "r2",
                "resource": { "kind": "conversation", "id": conv_id.to_string() },
                "subject": {
                    "kind": "person",
                    "id": kai.as_str(),
                    "organizationId": org_a.as_str(),
                },
            },
        }))
        .unwrap();
        assert_ok_response(dispatch(&state_before, &session, None, revoke_frame).await);
        assert_eq!(*apply_before.withdraw_attempts.lock().unwrap(), vec![1]);
        assert_eq!(apply_before.withdraw_commits.load(Ordering::SeqCst), 0);

        let apply_after = Arc::new(ToggleWithdrawApply::new(true));
        let link_after = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_b.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: apply_after.clone(),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: OrgKeys::new(vec![org_b_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                local_issuer: Some(Issuer::new("https://idp.example").unwrap()),
            },
        ));
        let linked_after = Arc::new(nessa_enterprise::link::application::LinkedOrganization {
            link: link_after,
            registry: auth,
            fence: Arc::new(NoopFence),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        });
        let offers_after = Arc::new(OfferLedger::new());
        let roster_after = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache,
            offers: offers_after.clone(),
            policy: visitor_policy.clone(),
            journal: None,
            clock,
            audience: AudienceId::new("gateway").unwrap(),
            organization: org_b.clone(),
            started_at_ms: 0,
        }));
        let visitor_after = Arc::new(VisitorRuntime {
            roster: roster_after,
            offers: offers_after.clone(),
            policy: visitor_policy,
            origin: "https://b.example".to_owned(),
            statement_signer: org_b_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        });

        let pending_1 =
            restore_enterprise_offers(&service, &org_b, &linked_after, &visitor_after, now_ms)
                .await;
        assert!(
            pending_1,
            "post-restart reconcile must retry unconfirmed withdrawal even when view omits offer"
        );
        assert_eq!(apply_after.withdraw_attempts.lock().unwrap().len(), 1);
        assert_eq!(apply_after.withdraw_commits.load(Ordering::SeqCst), 0);
        assert!(
            offers_after
                .get(&share_subject)
                .is_some_and(|entry| !entry.live),
            "restarted ledger must hold non-live entry for withdrawn floor"
        );

        apply_after.fail_withdraw.store(false, Ordering::SeqCst);
        let pending_2 =
            restore_enterprise_offers(&service, &org_b, &linked_after, &visitor_after, now_ms)
                .await;
        assert!(
            !pending_2,
            "committed post-restart withdrawal must clear pending_retry"
        );
        assert_eq!(apply_after.withdraw_attempts.lock().unwrap().len(), 2);
        assert_eq!(apply_after.withdraw_commits.load(Ordering::SeqCst), 1);

        let pending_3 =
            restore_enterprise_offers(&service, &org_b, &linked_after, &visitor_after, now_ms)
                .await;
        assert!(!pending_3);
        assert_eq!(
            apply_after.withdraw_attempts.lock().unwrap().len(),
            2,
            "confirmed post-restart withdrawal must not re-send on subsequent reconcile"
        );
        assert!(apply_after.offer_attempts.lock().unwrap().is_empty());
    }
}
