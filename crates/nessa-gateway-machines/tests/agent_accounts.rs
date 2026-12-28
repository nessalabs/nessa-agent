use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::domain::MembershipRole;
use nessa_contract_machines::methods::{
    AgentAccountsAdd, AgentAccountsDelete, AgentAccountsGetSignInCommand, AgentAccountsList,
    AgentAccountsRename, AgentAccountsSetDefault, AgentAccountsSetKey,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said, SignedIn};
use nessa_gateway_frame::Handle;
use nessa_gateway_machines::agents::application::{
    AccountFolders, AccountKeys, AccountLaunch, AccountSignIn, AdmissionParts, AgentAccounts,
    AgentPrograms, KeyFailed, NoAccountKeys, ProgramUnknown, SignInProvider,
};
use nessa_gateway_machines::agents::infrastructure::accounts::{
    agent_accounts_path, CedarAgentAccountPolicy, DiskAccountFolders, RandomAccountIds,
    SqliteAgentAccounts, SystemProcessGroups,
};
use nessa_gateway_machines::AgentAccountsArea;
use nessa_product_values::Method;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::{AgentId, AgentRegistry};
use serde_json::{json, Value};
use zeroize::Zeroizing;

#[derive(Default)]
struct Keys(Mutex<BTreeMap<String, Vec<u8>>>);

impl AccountKeys for Keys {
    fn read(
        &self,
        _: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(id.as_str())
            .cloned()
            .map(Zeroizing::new))
    }
    fn write(&self, _: AgentId, id: &AgentAccountId, key: &[u8]) -> Result<(), KeyFailed> {
        self.0
            .lock()
            .unwrap()
            .insert(id.as_str().to_owned(), key.to_vec());
        Ok(())
    }
    fn delete(&self, _: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed> {
        self.0.lock().unwrap().remove(id.as_str());
        Ok(())
    }
}

struct CodexOnly;

impl AgentPrograms for CodexOnly {
    fn program(&self, agent: AgentId) -> Result<Option<std::path::PathBuf>, ProgramUnknown> {
        Ok((agent == AgentId::CODEX).then(|| "/agents/codex/bin/codex".into()))
    }

    fn account_sign_in(&self, account: &AccountLaunch) -> AccountSignIn {
        AccountSignIn {
            provider: SignInProvider::Own,
            home: account.home.clone(),
        }
    }
}

fn area_with(
    directory: &std::path::Path,
    role: MembershipRole,
    keys: Arc<dyn AccountKeys>,
) -> AgentAccountsArea {
    let store = SqliteAgentAccounts::open(&agent_accounts_path(directory)).unwrap();
    let accounts = AgentAccounts::new(
        Box::new(store.clone()),
        Box::new(CedarAgentAccountPolicy::new().unwrap()),
        Box::new(DiskAccountFolders::new(directory)),
        Box::new(RandomAccountIds),
        Arc::new(
            nessa_catalog::infrastructure::baseline_listing(
                AgentRegistry::of_compiled(&[AgentId::CLAUDE, AgentId::CODEX]).expect("registry"),
            )
            .expect("catalog"),
        ),
        AdmissionParts {
            records: Box::new(store),
            groups: Box::new(SystemProcessGroups),
            gateway_run: "run".to_owned(),
            now_ms: || 0,
        },
    )
    .with_keys(keys)
    .with_programs(Arc::new(CodexOnly));
    accounts.start().unwrap();
    let standing = Arc::new(SignedIn::now("p1", "o1", role));
    AgentAccountsArea {
        accounts: Some(Arc::new(accounts)),
        access: standing.clone(),
        clock: standing,
    }
}

fn area(directory: &Path, role: MembershipRole) -> AgentAccountsArea {
    area_with(directory, role, Arc::new(NoAccountKeys))
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn moved(now: &Value) -> Result<Value, Said> {
    let details = json!({ "revision": now });
    Err((Happened::Nothing, "revision_moved", Some(details)))
}

async fn call<M: Method>(area: &AgentAccountsArea, params: Value) -> Result<Value, Said>
where
    AgentAccountsArea: Handle<M>,
{
    ask::<M>(area, &owner(person("p1", "o1")), params).await
}

#[tokio::test]
async fn a_person_adds_renames_and_picks_a_default_account() {
    let directory = tempfile::tempdir().unwrap();
    let area = area(directory.path(), MembershipRole::Admin);
    let listed = call::<AgentAccountsList>(&area, json!({})).await.unwrap();
    assert_eq!(listed["items"].as_array().unwrap().len(), 2);
    let add = json!({
        "requestId": "r1", "agent": "codex", "label": "Work", "kind": "folder"
    });
    let work = call::<AgentAccountsAdd>(&area, add.clone()).await.unwrap();
    assert_eq!(work["state"], "active");
    assert_eq!(work["signIn"], "unknown");
    assert_eq!(call::<AgentAccountsAdd>(&area, add).await.unwrap(), work);
    let id = work["accountId"].as_str().unwrap().to_owned();
    assert!(directory.path().join("accounts/codex").join(&id).is_dir());
    assert_eq!(
        call::<AgentAccountsAdd>(
            &area,
            json!({ "requestId": "r2", "agent": "codex", "label": "Work", "kind": "folder" })
        )
        .await,
        nothing("label_taken")
    );
    assert_eq!(
        call::<AgentAccountsAdd>(
            &area,
            json!({ "requestId": "r3", "agent": "codex", "label": "Key", "kind": "apiKey" })
        )
        .await,
        nothing("invalid_request")
    );
    let renamed = call::<AgentAccountsRename>(
        &area,
        json!({ "agent": "codex", "accountId": id, "label": "Job", "ifRevision": 1 }),
    )
    .await
    .unwrap();
    assert_eq!(renamed["revision"], 2);
    assert_eq!(
        call::<AgentAccountsRename>(
            &area,
            json!({ "agent": "codex", "accountId": id, "label": "Old", "ifRevision": 1 })
        )
        .await,
        moved(&json!(2))
    );
    assert_eq!(
        call::<AgentAccountsSetDefault>(&area, json!({ "agent": "codex", "accountId": id })).await,
        Ok(json!({}))
    );
    assert_eq!(
        call::<AgentAccountsSetDefault>(
            &area,
            json!({ "agent": "codex", "accountId": "acct_zzzzzzzzzz" })
        )
        .await,
        nothing("account_not_found")
    );
    let listed = call::<AgentAccountsList>(&area, json!({})).await.unwrap();
    let accounts = listed["items"].as_array().unwrap();
    assert_eq!(accounts.len(), 3);
    assert_eq!(accounts[2]["label"], "Job");
    assert_eq!(accounts[2]["isDefault"], true);
    let retried = call::<AgentAccountsAdd>(
        &area,
        json!({ "requestId": "r1", "agent": "codex", "label": "Work", "kind": "folder" }),
    )
    .await
    .unwrap();
    assert_eq!(retried, accounts[2].clone());
}

#[tokio::test]
async fn a_member_adds_their_own_account_but_does_not_rename_the_shared_default() {
    let directory = tempfile::tempdir().unwrap();
    let area = area(directory.path(), MembershipRole::Member);
    let work = call::<AgentAccountsAdd>(
        &area,
        json!({ "requestId": "r1", "agent": "codex", "label": "Work", "kind": "folder" }),
    )
    .await
    .unwrap();
    assert_eq!(
        call::<AgentAccountsRename>(
            &area,
            json!({ "agent": "codex", "accountId": "default", "label": "Mine", "ifRevision": 0 })
        )
        .await,
        nothing("not_allowed")
    );
    assert_eq!(
        call::<AgentAccountsSetDefault>(
            &area,
            json!({ "agent": "codex", "accountId": work["accountId"] })
        )
        .await,
        Ok(json!({}))
    );
}

#[tokio::test]
async fn a_member_sets_their_own_key_accounts_key_and_it_is_never_answered_back() {
    let directory = tempfile::tempdir().unwrap();
    let keys = Arc::new(Keys::default());
    let area = area_with(directory.path(), MembershipRole::Member, keys.clone());
    let made = call::<AgentAccountsAdd>(
        &area,
        json!({ "requestId": "r1", "agent": "claude", "label": "Key", "kind": "apiKey" }),
    )
    .await
    .unwrap();
    assert_eq!(made["keySet"], false);
    let id = made["accountId"].as_str().unwrap().to_owned();
    let set = json!({
        "requestId": "k1", "agent": "claude", "accountId": id, "key": "sk-secret-1",
        "ifRevision": made["revision"]
    });
    let keyed = call::<AgentAccountsSetKey>(&area, set.clone())
        .await
        .unwrap();
    assert_eq!(keyed["keySet"], true);
    assert_eq!(keyed["revision"], made["revision"].as_u64().unwrap() + 1);
    assert!(!keyed.to_string().contains("sk-secret"), "{keyed}");
    assert_eq!(
        call::<AgentAccountsSetKey>(&area, set).await.unwrap(),
        keyed
    );
    assert_eq!(
        keys.0.lock().unwrap().get(&id).map(Vec::as_slice),
        Some(&b"sk-secret-1"[..])
    );
    let refused = [
        (
            json!({ "requestId": "k2", "agent": "claude", "accountId": id, "key": "sk-secret-2", "ifRevision": made["revision"] }),
            moved(&keyed["revision"]),
        ),
        (
            json!({ "requestId": "k1", "agent": "claude", "accountId": id, "key": "sk-secret-2", "ifRevision": keyed["revision"] }),
            nothing("invalid_request"),
        ),
        (
            json!({ "requestId": "k3", "agent": "claude", "accountId": id, "key": "has space", "ifRevision": keyed["revision"] }),
            nothing("invalid_request"),
        ),
        (
            json!({ "requestId": "k4", "agent": "claude", "accountId": "default", "key": "sk-secret-2", "ifRevision": 0 }),
            nothing("not_allowed"),
        ),
        (
            json!({ "requestId": "k5", "agent": "claude", "accountId": "acct_zzzzzzzzzz", "key": "sk-secret-2", "ifRevision": 1 }),
            nothing("account_not_found"),
        ),
    ];
    for (params, answer) in refused {
        assert_eq!(
            call::<AgentAccountsSetKey>(&area, params.clone()).await,
            answer,
            "{params}"
        );
    }
    let listed = call::<AgentAccountsList>(&area, json!({})).await.unwrap();
    let row = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|account| account["accountId"] == id.as_str())
        .unwrap()
        .clone();
    assert_eq!(row, keyed);
}

#[tokio::test]
async fn a_member_gets_the_sign_in_for_their_own_folder_account_on_its_folder() {
    let directory = tempfile::tempdir().unwrap();
    let area = area_with(
        directory.path(),
        MembershipRole::Member,
        Arc::new(Keys::default()),
    );
    let mut made = BTreeMap::new();
    for (agent, kind) in [
        ("codex", "folder"),
        ("claude", "folder"),
        ("claude", "apiKey"),
    ] {
        let account = call::<AgentAccountsAdd>(&area,
            json!({ "requestId": format!("{agent}-{kind}"), "agent": agent, "label": kind, "kind": kind }),
        )
        .await
        .unwrap();
        made.insert(
            (agent, kind),
            account["accountId"].as_str().unwrap().to_owned(),
        );
    }
    let codex = &made[&("codex", "folder")];
    let command = call::<AgentAccountsGetSignInCommand>(
        &area,
        json!({ "agent": "codex", "accountId": codex }),
    )
    .await
    .unwrap();
    let folder = AccountFolders::path(
        &DiskAccountFolders::new(directory.path()),
        AgentId::CODEX,
        &AgentAccountId::parse(codex).unwrap(),
    );
    assert_eq!(
        command,
        json!({
            "program": "/agents/codex/bin/codex",
            "args": ["login"],
            "environment": [{ "name": "CODEX_HOME", "value": folder.to_str().unwrap() }]
        })
    );
    let refused = [
        (
            json!({ "agent": "claude", "accountId": made[&("claude", "folder")] }),
            "agent_not_installed",
        ),
        (
            json!({ "agent": "claude", "accountId": made[&("claude", "apiKey")] }),
            "invalid_request",
        ),
        (
            json!({ "agent": "codex", "accountId": "default" }),
            "not_allowed",
        ),
        (
            json!({ "agent": "codex", "accountId": "acct_zzzzzzzzzz" }),
            "account_not_found",
        ),
    ];
    for (params, code) in refused {
        assert_eq!(
            call::<AgentAccountsGetSignInCommand>(&area, params.clone()).await,
            nothing(code),
            "{params}"
        );
    }
}

#[tokio::test]
async fn a_member_removes_their_own_account_answered_removing_then_gone() {
    let directory = tempfile::tempdir().unwrap();
    let area = area_with(
        directory.path(),
        MembershipRole::Member,
        Arc::new(Keys::default()),
    );
    let made = call::<AgentAccountsAdd>(
        &area,
        json!({ "requestId": "r1", "agent": "codex", "label": "Work", "kind": "folder" }),
    )
    .await
    .unwrap();
    let id = made["accountId"].as_str().unwrap().to_owned();
    let refused = [
        (
            json!({ "agent": "codex", "accountId": id, "ifRevision": 99 }),
            moved(&made["revision"]),
        ),
        (
            json!({ "agent": "codex", "accountId": "default", "ifRevision": 0 }),
            nothing("not_allowed"),
        ),
        (
            json!({ "agent": "codex", "accountId": "acct_zzzzzzzzzz", "ifRevision": 1 }),
            nothing("account_not_found"),
        ),
    ];
    for (params, answer) in refused {
        assert_eq!(
            call::<AgentAccountsDelete>(&area, params.clone()).await,
            answer,
            "{params}"
        );
    }
    let removing = call::<AgentAccountsDelete>(
        &area,
        json!({ "agent": "codex", "accountId": id, "ifRevision": made["revision"] }),
    )
    .await
    .unwrap();
    assert_eq!(removing["state"], "removing");
    assert_eq!(removing["revision"], made["revision"].as_u64().unwrap() + 1);
    for _ in 0..200 {
        let listed = call::<AgentAccountsList>(&area, json!({})).await.unwrap();
        if listed["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|account| account["accountId"] != id.as_str())
        {
            return;
        }
        nessa_timer::clock::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the removed account is still listed");
}

#[derive(Default)]
struct LockedKeys;

impl AccountKeys for LockedKeys {
    fn read(
        &self,
        _: AgentId,
        _: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed> {
        Ok(None)
    }

    fn write(&self, _: AgentId, _: &AgentAccountId, _: &[u8]) -> Result<(), KeyFailed> {
        Err(KeyFailed)
    }

    fn delete(&self, _: AgentId, _: &AgentAccountId) -> Result<(), KeyFailed> {
        Err(KeyFailed)
    }
}

#[tokio::test]
async fn a_key_that_could_not_be_kept_may_have_been() {
    let directory = tempfile::tempdir().unwrap();
    let area = area_with(
        directory.path(),
        MembershipRole::Member,
        Arc::new(LockedKeys),
    );
    let add = json!({ "requestId": "r1", "agent": "claude", "label": "Key", "kind": "apiKey" });
    let made = call::<AgentAccountsAdd>(&area, add).await.unwrap();
    let set = json!({
        "requestId": "k1", "agent": "claude", "accountId": made["accountId"], "key": "sk-1",
        "ifRevision": made["revision"]
    });
    let refused = call::<AgentAccountsSetKey>(&area, set).await;
    assert_eq!(refused, unknown("unavailable"));
}

#[tokio::test]
async fn an_agent_or_account_nobody_has_changes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let area = area(directory.path(), MembershipRole::Admin);
    let agent =
        json!({ "requestId": "r1", "agent": "Not an agent", "label": "Work", "kind": "folder" });
    let refused = call::<AgentAccountsAdd>(&area, agent).await;
    assert_eq!(refused, nothing("invalid_request"));
    let account = json!({ "agent": "codex", "accountId": "../elsewhere" });
    let refused = call::<AgentAccountsSetDefault>(&area, account).await;
    assert_eq!(refused, nothing("invalid_request"));
}

#[tokio::test]
async fn a_caller_whose_standing_cannot_be_read_changes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    for (error, code) in [
        (AccessError::Unavailable, "unavailable"),
        (AccessError::CredentialRevoked, "not_allowed"),
    ] {
        let mut area = area(directory.path(), MembershipRole::Admin);
        area.access = Arc::new(SignedIn::unreadable(error));
        let add = json!({ "requestId": "r1", "agent": "codex", "label": "Work", "kind": "folder" });
        let refused = call::<AgentAccountsAdd>(&area, add).await;
        assert_eq!(refused, nothing(code));
        assert!(!directory.path().join("accounts/codex").exists());
    }
}

#[tokio::test]
async fn a_gateway_that_keeps_no_accounts_says_so_and_changes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let mut area = area(directory.path(), MembershipRole::Admin);
    area.accounts = None;
    let listed = call::<AgentAccountsList>(&area, json!({})).await;
    assert_eq!(listed, nothing("unavailable"));
    let chosen = json!({ "agent": "codex", "accountId": "default" });
    let chosen = call::<AgentAccountsSetDefault>(&area, chosen).await;
    assert_eq!(chosen, nothing("unavailable"));
}
