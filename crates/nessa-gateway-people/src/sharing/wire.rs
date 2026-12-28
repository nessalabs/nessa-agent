use nessa_auth::{
    application::resource_shares::ShareRole, application::resource_shares::SharedKind,
};
use nessa_auth::{
    domain::org_statement::is_org_qualified, domain::org_statement::org_qualified,
    domain::org_statement::split_org_qualified,
};
use nessa_auth::{domain::OrganizationId, domain::OwnerRef};
use nessa_contract_people::shapes::{
    ShareAccessLevel, ShareSubjectRef, ShareView, SharedResourceRef,
};
use nessa_conversation::application::{ResourceShare, SharedWork};
use nessa_gateway_frame::Refused;
use nessa_product_values::shapes::WorkOwner;

use super::invalid;

const fn kind_name(kind: SharedKind) -> &'static str {
    match kind {
        SharedKind::Channel => "project",
        SharedKind::Conversation => "session",
        SharedKind::Issue => "issue",
    }
}

fn named_kind(name: &str) -> Option<SharedKind> {
    match name {
        "project" => Some(SharedKind::Channel),
        "session" => Some(SharedKind::Conversation),
        "issue" => Some(SharedKind::Issue),
        _ => None,
    }
}

pub(super) fn resource<E>(
    reference: SharedResourceRef,
) -> Result<(SharedKind, String), Refused<E>> {
    let kind = named_kind(&reference.kind).ok_or(invalid())?;
    if reference.id.is_empty() {
        return Err(invalid());
    }
    Ok((kind, reference.id))
}

pub(super) fn subject<E>(reference: &ShareSubjectRef) -> Result<OwnerRef, Refused<E>> {
    let id = match &reference.organization_id {
        Some(organization) => OrganizationId::new(organization)
            .ok()
            .and_then(|organization| org_qualified(&organization, &reference.id))
            .ok_or(invalid())?,
        None if is_org_qualified(&reference.id) => return Err(invalid()),
        None => reference.id.clone(),
    };
    OwnerRef::parse(&reference.kind, &id).ok_or(invalid())
}

pub(super) fn role(access: ShareAccessLevel) -> ShareRole {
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

pub(super) fn resource_ref(kind: SharedKind, id: &str) -> SharedResourceRef {
    SharedResourceRef {
        kind: kind_name(kind).to_owned(),
        id: id.to_owned(),
    }
}

pub(super) fn subject_ref(subject: &OwnerRef) -> ShareSubjectRef {
    let (organization_id, id) = match split_org_qualified(subject.id()) {
        Some((organization, id)) => (Some(organization.to_owned()), id),
        None => (None, subject.id()),
    };
    ShareSubjectRef {
        kind: subject.kind().to_owned(),
        id: id.to_owned(),
        organization_id,
    }
}

pub(super) fn view(share: &ResourceShare, work: Option<SharedWork>) -> ShareView {
    let (owner, title, lead) = work.map_or((None, None, None), |work| {
        let owner = work.owner.subject();
        let owner = WorkOwner {
            kind: owner.kind().to_owned(),
            id: owner.id().to_owned(),
        };
        (Some(owner), work.title, work.lead)
    });
    ShareView {
        resource: resource_ref(share.target.kind, &share.target.id),
        owner,
        title,
        lead,
        subject: subject_ref(&share.subject),
        access: access(share.role),
        ends_at_ms: share.ends_at_ms,
        shared_by: share.shared_by.as_str().to_owned(),
        shared_at_ms: share.shared_at_ms,
        revision: share.revision,
    }
}
