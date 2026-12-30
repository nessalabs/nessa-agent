use std::sync::Arc;

use nessa_auth_ports::application::ports::{AccessError, Clock};
use nessa_auth_ports::domain::MembershipRole;
use nessa_contract_sessions::methods::{PermissionRulesList, PermissionRulesRevoke};
use nessa_contract_sessions::shapes::{
    PermissionRuleEffect, PermissionRuleReach, PermissionRulesListParams,
    PermissionRulesListResult, PermissionRulesRevokeParams, PermissionRulesRevokeResult,
};
use nessa_conversation::application::stand_ins::StandInPermissionRules;
use nessa_conversation::application::RuleCatalogError;
use nessa_conversation::domain::RuleReach;
use nessa_gateway_frame::testing::{owner, person, SignedIn};
use nessa_gateway_frame::{Handle, Refused};
use nessa_gateway_sessions::{CatalogRules, NoConversations, PermissionRulesArea, Standings};
use nessa_product_values::SharedRefusal;
use nessa_product_values::UnlistedCode;

struct At(u64);

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1000
    }
}

struct Setup {
    area: PermissionRulesArea,
    rules: Arc<StandInPermissionRules>,
}

fn setup(membership: Result<MembershipRole, AccessError>, now: u64) -> Setup {
    let mut denied = StandInPermissionRules::rule("denied", "codex");
    denied.effect = "deny";
    denied.reach = RuleReach::Site("example.com".to_owned());
    let mut unreadable = StandInPermissionRules::rule("unreadable", "claude");
    unreadable.effect = "perhaps";
    let rules = Arc::new(StandInPermissionRules::holding(vec![
        StandInPermissionRules::rule("allowed", "claude"),
        denied,
        unreadable,
    ]));
    Setup {
        area: PermissionRulesArea {
            standings: Standings {
                access: Arc::new(match membership {
                    Ok(role) => SignedIn::now("person", "org", role),
                    Err(error) => SignedIn::unreadable(error),
                }),
                clock: Arc::new(At(now)),
            },
            rules: Arc::new(CatalogRules(rules.clone())),
        },
        rules,
    }
}

fn an_owner() -> Setup {
    setup(Ok(MembershipRole::Admin), 100)
}

async fn list(
    area: &PermissionRulesArea,
) -> Result<PermissionRulesListResult, Refused<UnlistedCode>> {
    let params = PermissionRulesListParams {
        request_id: "list".to_owned(),
    };
    Handle::<PermissionRulesList>::handle(area, &owner(person("person", "org")), params).await
}

async fn revoke(
    area: &PermissionRulesArea,
    request_id: &str,
) -> Result<PermissionRulesRevokeResult, Refused<UnlistedCode>> {
    let params = PermissionRulesRevokeParams {
        request_id: request_id.to_owned(),
        rule_id: "allowed".to_owned(),
    };
    let caller = owner(person("person", "org"));
    Handle::<PermissionRulesRevoke>::handle(area, &caller, params).await
}

#[tokio::test]
async fn spec_sessarea_010_owner_lists_and_revokes() {
    let setup = an_owner();
    let answer = list(&setup.area).await.ok().unwrap();
    assert_eq!(answer.request_id, "list");
    assert_eq!(answer.items.len(), 2);
    let allowed = &answer.items[0];
    assert_eq!(
        (
            allowed.rule_id.as_str(),
            allowed.revision.as_str(),
            allowed.workspace.as_str(),
            allowed.source.as_str(),
            allowed.tool.as_str(),
            allowed.reach,
            allowed.target.as_deref(),
            allowed.effect,
        ),
        (
            "allowed",
            "1",
            "/work",
            "claude",
            "Bash",
            PermissionRuleReach::Tool,
            None,
            PermissionRuleEffect::Allow
        )
    );
    assert_eq!(answer.items[1].effect, PermissionRuleEffect::Deny);
    assert_eq!(answer.items[1].reach, PermissionRuleReach::Site);
    assert_eq!(answer.items[1].target.as_deref(), Some("example.com"));
    assert!(revoke(&setup.area, "revoke").await.ok().unwrap().applied);
}

async fn refused_untouched(setup: Setup, why: SharedRefusal) {
    assert_eq!(list(&setup.area).await.err().unwrap(), Refused::Shared(why));
    assert_eq!(
        revoke(&setup.area, "revoke").await.err().unwrap(),
        Refused::Shared(why)
    );
    assert!(setup.rules.revoked_by().is_empty());
}

#[tokio::test]
async fn spec_sessarea_010_member() {
    let setup = setup(Ok(MembershipRole::Member), 100);
    refused_untouched(setup, SharedRefusal::NotAllowed).await;
}

#[tokio::test]
async fn spec_sessarea_010_sign_in_over() {
    for (membership, now) in [
        (Ok(MembershipRole::Admin), 200),
        (Err(AccessError::CredentialRevoked), 100),
    ] {
        refused_untouched(setup(membership, now), SharedRefusal::NotSignedIn).await;
    }
}

#[tokio::test]
async fn spec_sessarea_010_membership_unread() {
    let setup = setup(Err(AccessError::Unavailable), 100);
    refused_untouched(setup, SharedRefusal::Unavailable).await;
}

#[tokio::test]
async fn spec_sessarea_011_revoked_once() {
    let setup = an_owner();
    let first = revoke(&setup.area, "revoke").await.ok().unwrap();
    assert_eq!((first.request_id.as_str(), first.applied), ("revoke", true));
    assert!(!revoke(&setup.area, "again").await.ok().unwrap().applied);
    let by = setup.rules.revoked_by();
    assert_eq!(by.len(), 1);
    assert_eq!(by[0].principal_id(), "person");
    assert_eq!(by[0].surface_id(), "credential-person");
    assert_eq!(by[0].request_id(), "revoke");
}

#[tokio::test]
async fn spec_sessarea_011_lost_answer() {
    let setup = an_owner();
    setup.rules.break_catalog(RuleCatalogError::Unavailable);
    assert_eq!(
        list(&setup.area).await.err().unwrap(),
        Refused::Shared(SharedRefusal::Unavailable)
    );
    assert_eq!(
        revoke(&setup.area, "revoke").await.err().unwrap(),
        Refused::UnknownShared(SharedRefusal::Unavailable)
    );
}

#[tokio::test]
async fn spec_sessarea_011_bad_request_id() {
    let setup = an_owner();
    assert_eq!(
        revoke(&setup.area, "").await.err().unwrap(),
        Refused::Shared(SharedRefusal::InvalidRequest)
    );
    assert_eq!(list(&setup.area).await.ok().unwrap().items.len(), 2);
}

#[tokio::test]
async fn spec_sessarea_012_no_permission_rules() {
    let mut setup = an_owner();
    setup.area.rules = Arc::new(NoConversations);
    let why = Refused::Because(UnlistedCode("not_supported"));
    assert_eq!(list(&setup.area).await.err().unwrap(), why);
    assert_eq!(revoke(&setup.area, "revoke").await.err().unwrap(), why);
}
