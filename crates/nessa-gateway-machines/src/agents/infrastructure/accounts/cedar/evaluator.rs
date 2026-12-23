//! The account management bundle: who may see, rename and choose an agent
//! account. Validated strictly when built; any error refuses.

use crate::agents::application::{
    AccountCaller, AccountManagement, AccountUseDecision, AccountUseFacts,
    AgentAccountManagementPolicyEvaluator,
};
use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, Schema, ValidationMode, Validator,
};
use nessa_types::agents::AccountKind;
use std::str::FromStr;

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");

/// Strictly validated account management policies.
pub struct CedarAgentAccountPolicy {
    schema: Schema,
    policies: PolicySet,
    authorizer: Authorizer,
}

/// The bundle did not validate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyUnavailable;

impl CedarAgentAccountPolicy {
    pub fn new() -> Result<Self, PolicyUnavailable> {
        Self::from_sources(SCHEMA, POLICIES)
    }

    fn from_sources(schema: &str, policies: &str) -> Result<Self, PolicyUnavailable> {
        let schema = Schema::from_json_str(schema).map_err(|_| PolicyUnavailable)?;
        let parsed = PolicySet::from_str(policies).map_err(|_| PolicyUnavailable)?;
        let mut policies = PolicySet::new();
        for policy in parsed.policies() {
            let id = policy
                .annotation("id")
                .filter(|id| !id.is_empty())
                .ok_or(PolicyUnavailable)?;
            policies
                .add(policy.new_id(PolicyId::new(id)))
                .map_err(|_| PolicyUnavailable)?;
        }
        let validation = Validator::new(schema.clone()).validate(&policies, ValidationMode::Strict);
        if !validation.validation_passed_without_warnings() {
            tracing::warn!(?validation, "the agent account policy did not validate");
            return Err(PolicyUnavailable);
        }
        Ok(Self {
            schema,
            policies,
            authorizer: Authorizer::new(),
        })
    }

    fn decide(
        &self,
        caller: &AccountCaller,
        what: AccountManagement,
        facts: &AccountUseFacts,
    ) -> Result<AccountUseDecision, PolicyUnavailable> {
        let uid = |kind: &str, id: &str| -> Result<EntityUid, PolicyUnavailable> {
            let kind = EntityTypeName::from_str(kind).map_err(|_| PolicyUnavailable)?;
            Ok(EntityUid::from_type_name_and_id(kind, EntityId::new(id)))
        };
        let caller_type = "NessaAgentAccount::Caller";
        let account_id = format!("{}/{}", facts.agent.name(), facts.account.as_str());
        let mut account = serde_json::json!({
            "agent": facts.agent.name(),
            "kind": match facts.kind {
                AccountKind::Default => "default",
                AccountKind::Folder => "folder",
                AccountKind::ApiKey => "apiKey",
            },
        });
        let mut entities = vec![serde_json::json!({
            "uid": {"type": caller_type, "id": caller.principal.as_str()},
            "attrs": {"role": caller.role, "active": caller.active},
            "parents": []
        })];
        if let Some(owner) = &facts.account_owner {
            account["owner"] = serde_json::json!({
                "__entity": {"type": caller_type, "id": owner.as_str()}
            });
        }
        entities.push(serde_json::json!({
            "uid": {"type": "NessaAgentAccount::Account", "id": account_id},
            "attrs": account,
            "parents": []
        }));
        let entities =
            Entities::from_json_value(serde_json::Value::Array(entities), Some(&self.schema))
                .map_err(|_| PolicyUnavailable)?;
        let action = uid("NessaAgentAccount::Action", what.name())?;
        let context =
            Context::from_json_value(serde_json::json!({}), Some((&self.schema, &action)))
                .map_err(|_| PolicyUnavailable)?;
        let request = Request::new(
            uid(caller_type, caller.principal.as_str())?,
            action,
            uid("NessaAgentAccount::Account", &account_id)?,
            context,
            Some(&self.schema),
        )
        .map_err(|_| PolicyUnavailable)?;
        let response = self
            .authorizer
            .is_authorized(&request, &self.policies, &entities);
        if response.diagnostics().errors().next().is_some() {
            return Err(PolicyUnavailable);
        }
        let mut policy_ids: Vec<String> = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .collect();
        policy_ids.sort();
        Ok(match response.decision() {
            Decision::Allow => AccountUseDecision::Allow,
            Decision::Deny => AccountUseDecision::Deny { policy_ids },
        })
    }
}

impl AgentAccountManagementPolicyEvaluator for CedarAgentAccountPolicy {
    fn may_manage(
        &self,
        caller: &AccountCaller,
        what: AccountManagement,
        facts: &AccountUseFacts,
    ) -> AccountUseDecision {
        self.decide(caller, what, facts)
            .unwrap_or_else(|PolicyUnavailable| AccountUseDecision::Deny {
                policy_ids: vec!["agent-account.unavailable".to_owned()],
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::domain::PrincipalId;
    use nessa_types::agents::accounts::AgentAccountId;
    use nessa_types::agents::AgentId;

    fn caller(id: &str, role: &str, active: bool) -> AccountCaller {
        AccountCaller {
            principal: PrincipalId::new(id).unwrap(),
            role: role.to_owned(),
            active,
            surface: "cred".to_owned(),
        }
    }

    fn account(owner: Option<&str>) -> AccountUseFacts {
        AccountUseFacts {
            account: match owner {
                Some(_) => AgentAccountId::parse("acct_abcde23456").unwrap(),
                None => AgentAccountId::default_account(),
            },
            agent: AgentId::CODEX,
            kind: if owner.is_some() {
                AccountKind::Folder
            } else {
                AccountKind::Default
            },
            account_owner: owner.map(|id| PrincipalId::new(id).unwrap()),
        }
    }

    fn allowed(caller: &AccountCaller, what: AccountManagement, facts: &AccountUseFacts) -> bool {
        let policy = CedarAgentAccountPolicy::new().expect("validates");
        policy.may_manage(caller, what, facts) == AccountUseDecision::Allow
    }

    #[test]
    fn an_owner_manages_their_own_account_and_nobody_else_does() {
        for what in [
            AccountManagement::See,
            AccountManagement::Rename,
            AccountManagement::Choose,
            AccountManagement::SignIn,
            AccountManagement::Remove,
        ] {
            assert!(allowed(
                &caller("p1", "member", true),
                what,
                &account(Some("p1"))
            ));
            assert!(!allowed(
                &caller("p2", "admin", true),
                what,
                &account(Some("p1"))
            ));
            assert!(!allowed(
                &caller("p1", "member", false),
                what,
                &account(Some("p1"))
            ));
        }
    }

    #[test]
    fn everyone_sees_and_chooses_the_default_and_only_an_admin_renames_or_signs_it_in() {
        let member = caller("p1", "member", true);
        let admin = caller("p2", "admin", true);
        assert!(allowed(&member, AccountManagement::See, &account(None)));
        assert!(allowed(&member, AccountManagement::Choose, &account(None)));
        assert!(!allowed(&member, AccountManagement::Rename, &account(None)));
        assert!(allowed(&admin, AccountManagement::Rename, &account(None)));
        assert!(allowed(&admin, AccountManagement::SignIn, &account(None)));
        assert!(!allowed(&member, AccountManagement::SignIn, &account(None)));
        assert!(!allowed(&admin, AccountManagement::Remove, &account(None)));
        assert!(!allowed(&member, AccountManagement::Remove, &account(None)));
    }

    #[test]
    fn a_person_adds_only_an_account_they_own() {
        let p1 = caller("p1", "member", true);
        assert!(allowed(&p1, AccountManagement::Add, &account(Some("p1"))));
        assert!(!allowed(&p1, AccountManagement::Add, &account(Some("p2"))));
        assert!(!allowed(&p1, AccountManagement::Add, &account(None)));
    }

    #[test]
    fn a_refusal_names_the_rule_that_decided_it() {
        let policy = CedarAgentAccountPolicy::new().expect("validates");
        assert_eq!(
            policy.may_manage(
                &caller("p1", "admin", false),
                AccountManagement::See,
                &account(Some("p1"))
            ),
            AccountUseDecision::Deny {
                policy_ids: vec!["agent-account.inactive".to_owned()]
            }
        );
    }

    #[derive(Clone, Copy, Debug)]
    enum Holder {
        Caller,
        Other,
        Shared,
    }

    struct Ask {
        role: &'static str,
        active: bool,
        holder: Holder,
        what: AccountManagement,
    }

    const ALL: [AccountManagement; 6] = [
        AccountManagement::Add,
        AccountManagement::See,
        AccountManagement::Rename,
        AccountManagement::Choose,
        AccountManagement::SignIn,
        AccountManagement::Remove,
    ];

    fn intended(ask: &Ask) -> nessa_policy_table::Decision {
        use nessa_policy_table::Decision::{Allow, Deny};
        if !ask.active {
            return Deny;
        }
        match (ask.holder, ask.what) {
            (Holder::Caller, _) => Allow,
            (Holder::Other, _) => Deny,
            (Holder::Shared, AccountManagement::See | AccountManagement::Choose) => Allow,
            (Holder::Shared, AccountManagement::Rename | AccountManagement::SignIn)
                if ask.role == "admin" =>
            {
                Allow
            }
            (Holder::Shared, _) => Deny,
        }
    }

    fn table() -> Vec<nessa_policy_table::Row<Ask>> {
        let mut rows = Vec::new();
        for role in ["member", "admin"] {
            for active in [true, false] {
                for holder in [Holder::Caller, Holder::Other, Holder::Shared] {
                    for what in ALL {
                        let ask = Ask {
                            role,
                            active,
                            holder,
                            what,
                        };
                        let name = format!("{role} active={active} {holder:?} {}", what.name());
                        let expected = intended(&ask);
                        rows.push(nessa_policy_table::Row::new(name, ask, expected));
                    }
                }
            }
        }
        rows
    }

    fn decide(
        policy: &CedarAgentAccountPolicy,
        row: &nessa_policy_table::Row<Ask>,
    ) -> nessa_policy_table::Decision {
        let ask = &row.request;
        let facts = account(match ask.holder {
            Holder::Caller => Some("p1"),
            Holder::Other => Some("p2"),
            Holder::Shared => None,
        });
        match policy.may_manage(&caller("p1", ask.role, ask.active), ask.what, &facts) {
            AccountUseDecision::Allow => nessa_policy_table::Decision::Allow,
            AccountUseDecision::Deny { .. } => nessa_policy_table::Decision::Deny,
        }
    }

    #[test]
    fn spec_aacct_007_manage_own_accounts_only() {
        let report = nessa_policy_table::check(
            POLICIES,
            |policies| CedarAgentAccountPolicy::from_sources(SCHEMA, policies),
            &table(),
            decide,
        );
        report.assert_every_policy_caught(&[(
            "agent-account.own",
            nessa_policy_table::Change::OperandDropped(0, "resource has owner".into()),
        )]);
    }
}
