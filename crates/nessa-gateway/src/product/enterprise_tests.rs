use super::result;
use super::success;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::domain::{EnterpriseId, OrgState};
use nessa_enterprise::link::application::{EnterpriseStatus, StatusRow, MAX_STATUS_ORGANIZATIONS};
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;

fn status(organizations: usize, admin: Option<bool>) -> EnterpriseStatus {
    EnterpriseStatus {
        enterprise: EnterpriseId::new("ent-e").unwrap(),
        name: "Acme".to_owned(),
        of_one: admin.is_some(),
        admin,
        organizations: (0..organizations)
            .map(|index| StatusRow {
                organization: OrganizationId::new(format!("o{index}")).unwrap(),
                name: format!("Org {index}"),
                state: if index == 1 {
                    OrgState::Leaving
                } else {
                    OrgState::Joined
                },
                yours: index == 0,
            })
            .collect(),
        revision: 4,
        issued_at_ms: 1_000,
        age_ms: 2_000,
        max_age_ms: 600_000,
        fresh: true,
    }
}

#[test]
fn the_answer_says_the_role_only_in_an_enterprise_of_one() {
    let of_one = serde_json::to_value(result("r1", status(1, Some(true)))).unwrap();
    assert_eq!(of_one["role"], "admin");
    assert_eq!(of_one["ofOne"], true);
    let member = serde_json::to_value(result("r1", status(1, Some(false)))).unwrap();
    assert_eq!(member["role"], "member");
    let served = serde_json::to_value(result("r1", status(3, None))).unwrap();
    assert!(served["role"].is_null());
    assert_eq!(served["organizations"][1]["state"], "leaving");
    assert_eq!(served["organizations"][0]["yours"], true);
    assert_eq!(served["view"]["ageMs"], 2_000);
    assert_eq!(served["complete"], true);
}

#[test]
fn past_the_bound_the_answer_is_cut_and_says_so() {
    let answer = result("r1", status(MAX_STATUS_ORGANIZATIONS + 1, None));
    assert!(answer.organizations.len() <= MAX_STATUS_ORGANIZATIONS);
    assert!(!answer.complete);
    let wire = success("r1", &answer).to_wire_text().unwrap();
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
}

fn with_long_names(organizations: usize) -> EnterpriseStatus {
    let mut answer = status(organizations, None);
    for (index, row) in answer.organizations.iter_mut().enumerate() {
        row.organization = OrganizationId::new(format!("{index:0>200}")).unwrap();
        row.name = "n".repeat(64);
    }
    answer
}

#[test]
fn the_answer_fits_one_frame_and_says_when_it_was_cut() {
    let answer = result("r1", with_long_names(MAX_STATUS_ORGANIZATIONS));
    let wire = success("r1", &answer).to_wire_text().unwrap();
    assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
    assert!(answer.organizations.len() < MAX_STATUS_ORGANIZATIONS);
    assert!(!answer.complete);
    assert_eq!(
        answer.organizations[0].organization_id,
        format!("{:0>200}", 0)
    );
    let one_more = result("r1", with_long_names(answer.organizations.len() + 1));
    assert_eq!(one_more.organizations.len(), answer.organizations.len());
    let exact = result("r1", with_long_names(answer.organizations.len()));
    assert!(exact.complete);
}

#[test]
fn prepare_change_accepts_each_admin_method_and_rejects_extraneous_fields() {
    use super::{
        prepare_change, EnterpriseIdentitySource, EnterpriseMembershipSource,
        EnterprisePrepareAdminPayload, OrgDirectoryListing, OrgRule,
    };
    use nessa_enterprise::application::AdminChange;
    use nessa_enterprise::domain::{InviteId, InviteRef};

    let empty = || EnterprisePrepareAdminPayload {
        organization_name: None,
        expires_at_ms: None,
        invite: None,
        organization: None,
        policy: None,
        identity: None,
        admins: None,
        person: None,
        display_name: None,
    };

    let invite_payload = EnterprisePrepareAdminPayload {
        organization_name: Some("Beta".to_owned()),
        expires_at_ms: Some(9_000_000),
        ..empty()
    };
    assert!(matches!(
        prepare_change("enterprise.invite", invite_payload),
        Some(AdminChange::Invite { .. })
    ));

    let extra_payload = EnterprisePrepareAdminPayload {
        organization_name: Some("Beta".to_owned()),
        expires_at_ms: Some(9_000_000),
        organization: Some("org-x".to_owned()),
        ..empty()
    };
    assert!(prepare_change("enterprise.invite", extra_payload).is_none());

    let inv_ref = InviteRef::of(&InviteId::new("inv-1").unwrap())
        .as_str()
        .to_owned();
    assert!(matches!(
        prepare_change(
            "enterprise.withdrawInvite",
            EnterprisePrepareAdminPayload {
                invite: Some(inv_ref),
                ..empty()
            },
        ),
        Some(AdminChange::WithdrawInvite { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.removeOrg",
            EnterprisePrepareAdminPayload {
                organization: Some("org-b".to_owned()),
                ..empty()
            },
        ),
        Some(AdminChange::RemoveOrg { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.setPolicy",
            EnterprisePrepareAdminPayload {
                policy: Some(OrgRule {
                    directory: OrgDirectoryListing::Hidden,
                    sharing_out: false,
                    sharing_in: true,
                }),
                ..empty()
            },
        ),
        Some(AdminChange::SetPolicy { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.setIdentity",
            EnterprisePrepareAdminPayload {
                identity: Some(EnterpriseIdentitySource {
                    issuer: "https://id.example".to_owned(),
                    client: "client-1".to_owned(),
                    membership: EnterpriseMembershipSource::Roster,
                }),
                ..empty()
            },
        ),
        Some(AdminChange::SetIdentity { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.admins.set",
            EnterprisePrepareAdminPayload {
                admins: Some(vec![nessa_enterprise::domain::PersonId::from_random(
                    [1; 17]
                )
                .as_str()
                .to_owned(),]),
                ..empty()
            },
        ),
        Some(AdminChange::SetAdmins { .. })
    ));
    let sample_person = nessa_enterprise::domain::PersonId::from_random([2; 17])
        .as_str()
        .to_owned();
    assert!(matches!(
        prepare_change(
            "enterprise.person.rename",
            EnterprisePrepareAdminPayload {
                person: Some(sample_person.clone()),
                display_name: Some("Alice".to_owned()),
                ..empty()
            },
        ),
        Some(AdminChange::Rename { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.person.suspend",
            EnterprisePrepareAdminPayload {
                person: Some(sample_person.clone()),
                ..empty()
            },
        ),
        Some(AdminChange::Suspend { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.person.remove",
            EnterprisePrepareAdminPayload {
                person: Some(sample_person.clone()),
                ..empty()
            },
        ),
        Some(AdminChange::Remove { .. })
    ));
    assert!(matches!(
        prepare_change(
            "enterprise.person.restore",
            EnterprisePrepareAdminPayload {
                person: Some(sample_person),
                ..empty()
            },
        ),
        Some(AdminChange::Restore { .. })
    ));
    assert!(prepare_change("enterprise.unknown", empty()).is_none());
}

#[test]
fn admin_failure_maps_every_relay_error_to_contract_codes() {
    use super::admin_failure;
    use nessa_enterprise::application::AdminRelayAnswer;
    use nessa_enterprise::domain::Refusal;

    let parse = |answer: AdminRelayAnswer| -> serde_json::Value {
        let text = admin_failure("req-1", answer).to_wire_text().unwrap();
        serde_json::from_str(&text).unwrap()
    };

    let refused = parse(AdminRelayAnswer::Refused(Refusal::NotPermitted));
    assert_eq!(refused["error"]["code"], "enterprise_refused");
    assert_eq!(refused["error"]["details"]["refusal"], "forbidden");

    let sign_in = parse(AdminRelayAnswer::SessionInvalid);
    assert_eq!(sign_in["error"]["code"], "enterprise_sign_in_required");

    let conflict = parse(AdminRelayAnswer::Conflict);
    assert_eq!(conflict["error"]["code"], "revision_conflict");

    let unavailable = parse(AdminRelayAnswer::Unavailable);
    assert_eq!(unavailable["error"]["code"], "enterprise_unavailable");
}
