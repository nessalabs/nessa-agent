use super::{validate_target_snapshot, Target, TargetInvalid};
use nessa_auth::application::dto::CredentialTransitionDto;
use nessa_auth::application::origin::CredentialOrigin;
use nessa_auth::application::ports::{AccessSnapshot, PersonStanding};
use nessa_auth::domain::{
    AudienceId, Credential, CredentialId, CredentialTransition, Initiator, IssuanceCause,
    Membership, MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId,
    PrincipalKind, Resource, ResourceId, TransitionCause,
};

#[allow(clippy::too_many_arguments)]
fn build_snapshot(
    cred_id: &str,
    cred_principal: &str,
    cred_org: &str,
    audience: &str,
    issued_at: u64,
    expires_at: u64,
    member_principal: &str,
    member_org: &str,
    member_status: MembershipStatus,
) -> AccessSnapshot {
    let credential = Credential::new(
        CredentialId::new(cred_id).unwrap(),
        PrincipalId::new(cred_principal).unwrap(),
        OrganizationId::new(cred_org).unwrap(),
        AudienceId::new(audience).unwrap(),
        issued_at,
        expires_at,
        Vec::new(),
    )
    .unwrap();
    let transition = CredentialTransition::new(
        credential.id().clone(),
        None,
        credential.lifecycle(),
        TransitionCause::Issued(IssuanceCause::WebhookIssue),
        Initiator::Principal(PrincipalId::new("owner").unwrap()),
        credential.issued_at(),
    )
    .unwrap();
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto::record(&transition, 1, 1, Some("req-1".to_owned())),
        &credential,
    )
    .unwrap();
    let membership = Membership::new(
        MembershipId::new("member-1").unwrap(),
        PrincipalId::new(member_principal).unwrap(),
        OrganizationId::new(member_org).unwrap(),
        MembershipRole::Member,
        member_status,
    );
    AccessSnapshot {
        credential,
        membership,
        origin,
        revocation: None,
        principal_kind: PrincipalKind::Human,
        standing: PersonStanding::Active,
        view_revision: None,
        revision: 1,
    }
}

fn valid_target() -> Target {
    Target {
        credential: CredentialId::new("cred-1").unwrap(),
        principal: PrincipalId::new("hook-1").unwrap(),
        organization: OrganizationId::new("org-1").unwrap(),
        owner: PrincipalId::new("owner").unwrap(),
    }
}

fn valid_gateway() -> Resource {
    Resource::new(
        OrganizationId::new("org-1").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    )
}

fn valid_snapshot() -> AccessSnapshot {
    build_snapshot(
        "cred-1",
        "hook-1",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Active,
    )
}

#[test]
fn validate_target_snapshot_accepts_matching_active_snapshot() {
    assert_eq!(
        validate_target_snapshot(&valid_snapshot(), &valid_target(), &valid_gateway(), 150),
        Ok(())
    );
}

#[test]
fn validate_target_snapshot_rejects_each_mismatch() {
    let target = valid_target();
    let gateway = valid_gateway();

    // 1. credential id mismatch
    let s = build_snapshot(
        "cred-other",
        "hook-1",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 2. credential principal mismatch
    let s = build_snapshot(
        "cred-1",
        "hook-other",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 3. credential organization mismatch
    let s = build_snapshot(
        "cred-1",
        "hook-1",
        "org-other",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 4. audience id mismatch against gateway
    let s = build_snapshot(
        "cred-1",
        "hook-1",
        "org-1",
        "gw-other",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 5. credential organization mismatch against gateway organization
    let other_gateway = Resource::new(
        OrganizationId::new("org-other").unwrap(),
        ResourceId::new("gw-1").unwrap(),
    );
    assert_eq!(
        validate_target_snapshot(&valid_snapshot(), &target, &other_gateway, 150),
        Err(TargetInvalid)
    );

    // 6. membership principal mismatch
    let s = build_snapshot(
        "cred-1",
        "hook-1",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-other",
        "org-1",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 7. membership organization mismatch
    let s = build_snapshot(
        "cred-1",
        "hook-1",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-other",
        MembershipStatus::Active,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 8. inactive membership
    let s = build_snapshot(
        "cred-1",
        "hook-1",
        "org-1",
        "gw-1",
        100,
        200,
        "hook-1",
        "org-1",
        MembershipStatus::Disabled,
    );
    assert_eq!(
        validate_target_snapshot(&s, &target, &gateway, 150),
        Err(TargetInvalid)
    );

    // 9. expired credential at now_seconds
    assert_eq!(
        validate_target_snapshot(&valid_snapshot(), &target, &gateway, 200),
        Err(TargetInvalid)
    );
}
