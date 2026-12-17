use super::result;
use super::success;
use crate::enterprise::application::{EnterpriseStatus, StatusRow, MAX_STATUS_ORGANIZATIONS};
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::domain::{EnterpriseId, OrgState};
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
