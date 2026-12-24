use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth::application::group_admin::{
    GroupAdmin, GroupAdminError, GroupChangeOutcome, GroupChangeRequest, GroupsView, OwnerReach,
    OwnerWorkStores,
};
use nessa_auth::application::ports::{AccessError, PortFuture};
use nessa_auth::domain::{Group, GroupId, GroupName, GroupStatus, OrganizationId, PrincipalId};
use nessa_contract_machines::methods::{
    BudgetList, BudgetRemove, BudgetSet, ModelAccountClearKey, ModelAccountSetKey,
};
use nessa_conversation::application::model_accounts::{
    ModelAccountApplied, ModelAccountChange, ModelAccountStore, ModelAccounts,
};
use nessa_deployment::application::Revision;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_machines::{BudgetsArea, Ledger, ModelAccountsArea, ModelKeys};
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_model_egress::application::{
    AccountsAt, CostLimitStore, EgressStoreError, KeyProbe, LimitApplied, ModelGateway,
    ModelKeyWriter, ProviderKey, RowPage, RowQuery, UpstreamExchange, UpstreamFailure,
    UpstreamRequest, UsageRead,
};
use nessa_model_egress::domain::{BudgetScope, CostLimit, LimitPeriod, LimitsAt, RequestId};
use serde_json::{json, Value};

struct Groups;

impl GroupAdmin for Groups {
    fn owners<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        Box::pin(async { Err(AccessError::Denied) })
    }

    fn groups<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, GroupsView, GroupAdminError> {
        let named = |id: &str, parent: Option<&str>| Group {
            id: GroupId::new(id).unwrap(),
            organization: organization.clone(),
            status: GroupStatus::Active,
            parent: parent.map(|parent| GroupId::new(parent).unwrap()),
            name: GroupName::new(id).unwrap(),
        };
        let groups = vec![named("root", None), named("design", Some("root"))];
        Box::pin(async move {
            Ok(GroupsView {
                revision: 1,
                groups,
                members: Vec::new(),
            })
        })
    }

    fn change<'a>(
        &'a self,
        _: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        panic!("no test here changes a group")
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Save {
    Answers(LimitApplied),
    Fails,
}

struct Limits {
    save: Save,
    replay_fails: bool,
    replayed: Option<LimitApplied>,
    put: Mutex<Vec<String>>,
}

impl Limits {
    fn answering(save: Save) -> Self {
        Self {
            save,
            replay_fails: false,
            replayed: None,
            put: Mutex::default(),
        }
    }

    fn saved(&self, what: String) -> Result<LimitApplied, EgressStoreError> {
        self.put.lock().unwrap().push(what);
        match self.save {
            Save::Answers(applied) => Ok(applied),
            Save::Fails => Err(EgressStoreError::NotHolder),
        }
    }
}

#[async_trait]
impl CostLimitStore for Limits {
    async fn list(&self) -> Result<LimitsAt, EgressStoreError> {
        Err(EgressStoreError::NotHolder)
    }

    async fn put(
        &self,
        request: &str,
        expected: u64,
        limit: &CostLimit,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.saved(format!("{request} at {expected} by {}", limit.set_by))
    }

    async fn remove(
        &self,
        request: &str,
        expected: u64,
        _: &BudgetScope,
        _: LimitPeriod,
        by: &str,
    ) -> Result<LimitApplied, EgressStoreError> {
        self.saved(format!("{request} at {expected} by {by}"))
    }

    async fn replayed(&self, _: &str, _: &str) -> Result<Option<LimitApplied>, EgressStoreError> {
        if self.replay_fails {
            return Err(EgressStoreError::NotHolder);
        }
        Ok(self.replayed)
    }
}

#[async_trait]
impl UsageRead for Limits {
    async fn rows(&self, _: &RowQuery) -> Result<RowPage, EgressStoreError> {
        Err(EgressStoreError::NotHolder)
    }

    async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
        Err(EgressStoreError::NotHolder)
    }

    async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
        Err(EgressStoreError::NotHolder)
    }
}

fn nothing(code: &'static str) -> Said {
    (Happened::Nothing, code, None)
}

fn unknown(code: &'static str) -> Said {
    (Happened::Unknown, code, None)
}

fn budgets(limits: &Arc<Limits>) -> BudgetsArea {
    BudgetsArea {
        ledger: Some(Ledger {
            limits: limits.clone(),
            usage: limits.clone(),
        }),
        groups: Some(Arc::new(Groups)),
    }
}

fn limit(scope: Value) -> Value {
    json!({"requestId": "r1", "revision": 4, "scope": scope, "period": "month", "limitMicros": 5})
}

fn unlimited(scope: Value) -> Value {
    json!({"requestId": "r1", "revision": 4, "scope": scope, "period": "month"})
}

#[tokio::test]
async fn a_budget_change_says_whether_it_may_have_been_saved() {
    let ada = owner(person("ada", "acme"));
    let whole = || json!({"kind": "organization"});
    let moved = |code| (Happened::Nothing, code, Some(json!({"revision": 9})));
    for (save, set, removed) in [
        (
            Save::Fails,
            unknown("budget_store_unavailable"),
            unknown("budget_store_unavailable"),
        ),
        (
            Save::Answers(LimitApplied::Stale { revision: 9 }),
            moved("revision_conflict"),
            moved("revision_conflict"),
        ),
        (
            Save::Answers(LimitApplied::Reused),
            nothing("request_reused"),
            nothing("request_reused"),
        ),
        (
            Save::Answers(LimitApplied::Full),
            nothing("budget_capacity"),
            unknown("temporarily_unavailable"),
        ),
    ] {
        let area = budgets(&Arc::new(Limits::answering(save)));
        let refused = ask::<BudgetSet>(&area, &ada, limit(whole())).await;
        assert_eq!(refused.unwrap_err(), set);
        let refused = ask::<BudgetRemove>(&area, &ada, unlimited(whole())).await;
        assert_eq!(refused.unwrap_err(), removed);
    }
}

#[tokio::test]
async fn a_budget_is_set_in_the_callers_name_once() {
    let ada = owner(person("ada", "acme"));
    let applied = Save::Answers(LimitApplied::Applied { revision: 5 });
    let limits = Arc::new(Limits::answering(applied));
    let team = json!({"kind": "team", "id": "design"});
    let set = ask::<BudgetSet>(&budgets(&limits), &ada, limit(team)).await;
    assert_eq!(set.unwrap(), json!({"revision": 5}));
    assert_eq!(*limits.put.lock().unwrap(), ["r1 at 4 by ada"]);
    let repeated = Arc::new(Limits {
        replayed: Some(LimitApplied::Applied { revision: 5 }),
        ..Limits::answering(Save::Fails)
    });
    let gone = json!({"kind": "team", "id": "gone"});
    let again = ask::<BudgetSet>(&budgets(&repeated), &ada, limit(gone)).await;
    assert_eq!(again.unwrap(), json!({"revision": 5}));
    assert!(repeated.put.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_budget_that_was_never_tried_changed_nothing_unless_its_request_may_be_saved() {
    let ada = owner(person("ada", "acme"));
    let limits = Arc::new(Limits::answering(Save::Fails));
    let area = budgets(&limits);
    for scope in [
        json!({"kind": "team", "id": "root"}),
        json!({"kind": "team", "id": "gone"}),
        json!({"kind": "person", "id": "zoe"}),
    ] {
        let refused = ask::<BudgetSet>(&area, &ada, limit(scope)).await;
        assert_eq!(refused.unwrap_err(), nothing("budget_subject_not_found"));
    }
    for scope in [json!({"kind": "team"}), json!({"kind": "planet"})] {
        let refused = ask::<BudgetSet>(&area, &ada, limit(scope)).await;
        assert_eq!(refused.unwrap_err(), nothing("invalid_request"));
    }
    let list = ask::<BudgetList>(&area, &ada, json!({})).await;
    assert_eq!(list.unwrap_err(), nothing("budget_store_unavailable"));
    let unread = Arc::new(Limits {
        replay_fails: true,
        ..Limits::answering(Save::Fails)
    });
    let whole = json!({"kind": "organization"});
    let refused = ask::<BudgetSet>(&budgets(&unread), &ada, limit(whole)).await;
    assert_eq!(refused.unwrap_err(), unknown("budget_store_unavailable"));
    assert!(limits.put.lock().unwrap().is_empty());
    assert!(unread.put.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_key_request_that_may_be_saved_already_never_says_that_nothing_happened() {
    let ada = owner(person("ada", "acme"));
    let keys = holding_a_key();
    let accounts = Accounts::applying(None);
    let unread = Err(TeamStoreError::Deposed);
    accounts.recorded.lock().unwrap().push(unread);
    let area = model_keys(accounts, &keys, KeyProbe::Accepted);
    let refused = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 4)).await;
    assert_eq!(
        refused.unwrap_err(),
        unknown("model_account_store_unavailable")
    );
    assert_eq!(keys.of_design().as_deref(), Some(OLD));
}

#[derive(Default)]
struct Keys {
    kept: Mutex<BTreeMap<String, String>>,
    writes_left: Mutex<Option<u32>>,
}

impl Keys {
    fn write(
        &self,
        group: &str,
        key: Option<&ProviderKey>,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        let mut left = self.writes_left.lock().unwrap();
        match left.as_mut() {
            Some(0) => return Err(EgressStoreError::NotHolder),
            Some(left) => *left -= 1,
            None => {}
        }
        let mut kept = self.kept.lock().unwrap();
        let before = match key {
            Some(key) => kept.insert(group.to_owned(), key.expose().to_owned()),
            None => kept.remove(group),
        };
        Ok(before.map(ProviderKey::new))
    }

    fn of_design(&self) -> Option<String> {
        self.kept.lock().unwrap().get("design").cloned()
    }
}

#[async_trait]
impl ModelKeyWriter for Keys {
    async fn set(
        &self,
        _: &str,
        group: &str,
        _: EgressProvider,
        key: &ProviderKey,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        self.write(group, Some(key))
    }

    async fn clear(
        &self,
        _: &str,
        group: &str,
        _: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        self.write(group, None)
    }
}

struct Accounts {
    applied: Option<ModelAccountApplied>,
    recorded: Mutex<Vec<Result<Option<ModelAccountApplied>, TeamStoreError>>>,
}

impl Accounts {
    fn applying(applied: Option<ModelAccountApplied>) -> Self {
        Self {
            applied,
            recorded: Mutex::default(),
        }
    }
}

#[async_trait]
impl ModelAccountStore for Accounts {
    async fn read(&self, _: &OrganizationId) -> Result<ModelAccounts, TeamStoreError> {
        Ok(ModelAccounts {
            revision: Revision::new(4),
            ..ModelAccounts::empty()
        })
    }

    async fn replayed(
        &self,
        _: &OrganizationId,
        _: &str,
        _: &ModelAccountChange,
        _: &str,
    ) -> Result<Option<ModelAccountApplied>, TeamStoreError> {
        self.recorded.lock().unwrap().pop().unwrap_or(Ok(None))
    }

    async fn apply(
        &self,
        _: &OrganizationId,
        _: Revision,
        _: &str,
        _: ModelAccountChange,
        _: &str,
    ) -> Result<ModelAccountApplied, TeamStoreError> {
        self.applied.clone().ok_or(TeamStoreError::Deposed)
    }
}

struct Provider(KeyProbe);

#[async_trait]
impl ModelGateway for Provider {
    fn provider(&self) -> EgressProvider {
        EgressProvider::Anthropic
    }

    async fn probe(&self, _: &ProviderKey) -> KeyProbe {
        self.0
    }

    async fn forward(
        &self,
        _: UpstreamRequest,
        _: ProviderKey,
        _: RequestId,
    ) -> Result<UpstreamExchange, UpstreamFailure> {
        Err(UpstreamFailure::NotSent)
    }
}

const OLD: &str = "sk-old";
const NEW: &str = "sk-new";

fn holding_a_key() -> Arc<Keys> {
    let keys = Keys::default();
    let old = ("design".to_owned(), OLD.to_owned());
    keys.kept.lock().unwrap().extend([old]);
    Arc::new(keys)
}

fn model_keys(accounts: Accounts, keys: &Arc<Keys>, probe: KeyProbe) -> ModelAccountsArea {
    let kept = ModelKeys {
        accounts: Arc::new(accounts),
        keys: keys.clone(),
        providers: vec![Arc::new(Provider(probe))],
    };
    ModelAccountsArea::new(Some(kept), Some(Arc::new(Groups)), None)
}

fn set_key(group: &str, revision: u64) -> Value {
    json!({
        "requestId": "r1",
        "revision": revision,
        "groupId": group,
        "provider": "anthropic",
        "apiKey": NEW,
    })
}

#[tokio::test]
async fn a_key_the_provider_did_not_take_is_never_written() {
    let ada = owner(person("ada", "acme"));
    for (probe, code) in [
        (KeyProbe::Rejected, "model_key_rejected"),
        (KeyProbe::Unanswered, "model_provider_unanswered"),
    ] {
        let keys = holding_a_key();
        let area = model_keys(Accounts::applying(None), &keys, probe);
        let refused = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 4)).await;
        assert_eq!(refused.unwrap_err(), nothing(code));
        assert_eq!(keys.of_design().as_deref(), Some(OLD));
    }
}

#[tokio::test]
async fn a_key_change_that_was_not_made_leaves_the_old_key_and_says_so() {
    let ada = owner(person("ada", "acme"));
    let stale = (
        Happened::Nothing,
        "revision_conflict",
        Some(json!({"revision": 9})),
    );
    let moved = Some(ModelAccountApplied::Stale(Revision::new(9)));
    let reused = Some(ModelAccountApplied::Reused);
    for (applied, said) in [(moved, stale), (reused, nothing("request_reused"))] {
        let keys = holding_a_key();
        let area = model_keys(Accounts::applying(applied), &keys, KeyProbe::Accepted);
        let refused = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 4)).await;
        assert_eq!(refused.unwrap_err(), said);
        assert_eq!(keys.of_design().as_deref(), Some(OLD));
    }
    let keys = holding_a_key();
    let area = model_keys(Accounts::applying(None), &keys, KeyProbe::Accepted);
    let early = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 3)).await;
    let at_four = Some(json!({"revision": 4}));
    let conflict = (Happened::Nothing, "revision_conflict", at_four);
    assert_eq!(early.unwrap_err(), conflict);
    let gone = ask::<ModelAccountSetKey>(&area, &ada, set_key("gone", 4)).await;
    assert_eq!(gone.unwrap_err(), nothing("group_not_found"));
    assert_eq!(keys.of_design().as_deref(), Some(OLD));
}

#[tokio::test]
async fn spec_macc_001_a_commit_without_an_answer_puts_the_key_back_and_may_have_happened() {
    let ada = owner(person("ada", "acme"));
    let keys = holding_a_key();
    let area = model_keys(Accounts::applying(None), &keys, KeyProbe::Accepted);
    let lost = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 4)).await;
    assert_eq!(
        lost.unwrap_err(),
        unknown("model_account_store_unavailable")
    );
    assert_eq!(keys.of_design().as_deref(), Some(OLD));
}

#[tokio::test]
async fn a_commit_that_turns_out_to_be_recorded_keeps_the_new_key() {
    let ada = owner(person("ada", "acme"));
    let recorded = ModelAccountApplied::Repeated(Revision::new(5));
    for after_the_commit in [Ok(Some(recorded)), Err(TeamStoreError::Deposed)] {
        let keys = holding_a_key();
        let accounts = Accounts::applying(None);
        let answers = vec![after_the_commit, Ok(None), Ok(None)];
        *accounts.recorded.lock().unwrap() = answers;
        let area = model_keys(accounts, &keys, KeyProbe::Accepted);
        let lost = ask::<ModelAccountSetKey>(&area, &ada, set_key("design", 4)).await;
        assert_eq!(
            lost.unwrap_err(),
            unknown("model_account_store_unavailable")
        );
        assert_eq!(keys.of_design().as_deref(), Some(NEW));
    }
}

#[tokio::test]
async fn a_key_that_could_not_be_put_back_may_be_in_use() {
    let ada = owner(person("ada", "acme"));
    let keys = holding_a_key();
    *keys.writes_left.lock().unwrap() = Some(1);
    let moved = Some(ModelAccountApplied::Stale(Revision::new(9)));
    let area = model_keys(Accounts::applying(moved), &keys, KeyProbe::Accepted);
    let cleared = json!({
        "requestId": "r1",
        "revision": 4,
        "groupId": "design",
        "provider": "anthropic",
    });
    let refused = ask::<ModelAccountClearKey>(&area, &ada, cleared).await;
    assert_eq!(
        refused.unwrap_err(),
        unknown("model_account_store_unavailable")
    );
    assert_eq!(keys.of_design(), None);
}
