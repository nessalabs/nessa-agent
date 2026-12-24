use std::sync::Arc;

use super::groups::{code, registry, session};
use super::state::ProductRouteState;
use crate::conversation::application::model_accounts::{
    ModelAccountApplied, ModelAccountChange, ModelAccountStore, ModelAccounts,
};
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::MembershipRole;
use nessa_auth::domain::OrganizationId;
use nessa_conversation_stores::infrastructure::agent_profiles::{TeamProfileStore, SCHEMA};
use nessa_deployment::application::Revision;
use nessa_deployment::Epoch;
use nessa_gateway_machines::{ModelAccountsArea, ModelKeys};
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_model_egress::application::KeyProbe;
use nessa_model_egress::infrastructure::fake::FakeGateway;
use nessa_model_egress::infrastructure::keys_file::FileModelKeys;
use serde_json::{json, Value};

const RESULTS: [(&str, &str); 3] = [
    ("modelAccount.get", "ModelAccountView"),
    ("modelAccount.setKey", "ModelAccountChangeResult"),
    ("modelAccount.clearKey", "ModelAccountChangeResult"),
];

const KEY: &str = "sk-ant-test-0123456789";

async fn call(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: &str,
    params: Value,
) -> Result<Value, (String, Option<Value>)> {
    let answer = super::groups::call(state, session, method, params).await;
    let shape = RESULTS.iter().find(|(name, _)| *name == method);
    if let (Ok(payload), Some((_, result))) = (&answer, shape) {
        let wire: Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let schema = json!({ "$defs": wire["$defs"], "$ref": format!("#/$defs/{result}") });
        let validator = jsonschema::validator_for(&schema).unwrap();
        let errors: Vec<String> = validator
            .iter_errors(payload)
            .map(|e| e.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "{method} answered off the wire shape: {errors:?}"
        );
    }
    if let Err((code, _)) = &answer {
        let wire: Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let codes = wire["$defs"]["ModelAccountErrorCode"]["enum"]
            .as_array()
            .unwrap();
        assert!(
            ["forbidden", "request_reused"].contains(&code.as_str())
                || codes.iter().any(|listed| listed == code),
            "{method} refused with {code}, which ModelAccountErrorCode does not list"
        );
    }
    answer
}

struct Fixture {
    bare: ProductRouteState,
    state: ProductRouteState,
    session: AuthenticatedSession,
    anthropic: Arc<FakeGateway>,
    keys: std::path::PathBuf,
}

fn routes(directory: &tempfile::TempDir) -> (ModelKeys, Arc<FakeGateway>, std::path::PathBuf) {
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(TeamProfileStore::new(
        nessa_sql::SqlStore::sqlite(&private.join("team-profiles.sqlite3"), SCHEMA, Epoch::FIRST)
            .unwrap(),
    ));
    let keys = directory.path().join("egress").join("model-keys.json");
    let anthropic = Arc::new(FakeGateway::new(EgressProvider::Anthropic));
    let openai = Arc::new(FakeGateway::new(EgressProvider::Openai));
    let routes = ModelKeys {
        accounts: store,
        keys: Arc::new(FileModelKeys::new(keys.clone())),
        providers: vec![anthropic.clone(), openai],
    };
    (routes, anthropic, keys)
}

fn keeping(state: ProductRouteState, kept: Option<ModelKeys>) -> ProductRouteState {
    let accounts = &state.accounts;
    let area = ModelAccountsArea::new(
        kept,
        accounts.groups.clone(),
        accounts.group_admission.clone(),
    );
    state.with_areas(area.routes())
}

async fn fixture(directory: &tempfile::TempDir, role: MembershipRole) -> Fixture {
    let (state, session) = session(role, registry(directory)).await;
    let (routes, anthropic, keys) = self::routes(directory);
    Fixture {
        bare: state.clone(),
        state: keeping(state, Some(routes)),
        session,
        anthropic,
        keys,
    }
}

impl Fixture {
    async fn call(&self, method: &str, params: Value) -> Result<Value, (String, Option<Value>)> {
        call(&self.state, &self.session, method, params).await
    }

    async fn root(&self) -> String {
        let listed = self.call("group.list", json!({})).await.unwrap();
        listed["groups"][0]["id"].as_str().unwrap().to_owned()
    }

    async fn team(&self, name: &str) -> String {
        let root = self.root().await;
        let listed = self.call("group.list", json!({})).await.unwrap();
        let made = self
            .call(
                "group.create",
                json!({"revision": listed["revision"], "parentId": root, "name": name}),
            )
            .await
            .unwrap();
        made["groupId"].as_str().unwrap().to_owned()
    }

    fn stored(&self) -> Value {
        match std::fs::read(&self.keys) {
            Ok(text) => serde_json::from_slice(&text).unwrap(),
            Err(_) => json!({}),
        }
    }
}

fn set(request: &str, revision: u64, group: &str, key: &str) -> Value {
    json!({
        "requestId": request, "revision": revision, "groupId": group,
        "provider": "anthropic", "apiKey": key,
    })
}

#[tokio::test]
async fn spec_macc_001_set_read_and_clear_a_team_key() {
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Admin).await;
    let root = fixture.root().await;
    let red = fixture.team("Red").await;
    assert_eq!(
        fixture
            .call("modelAccount.get", json!({"groupId": root}))
            .await
            .unwrap(),
        json!({"groupId": root, "revision": 0, "keys": [], "fallsBackToOrganization": false})
    );
    assert_eq!(
        fixture
            .call("modelAccount.setKey", set("red-1", 0, &red, KEY))
            .await
            .unwrap(),
        json!({"requestId": "red-1", "applied": true, "revision": 1})
    );
    let name = format!("organization/model-key:{red}:anthropic");
    assert_eq!(fixture.stored()[&name], KEY);
    assert_eq!(
        fixture
            .call("modelAccount.setKey", set("red-1", 0, &red, KEY))
            .await
            .unwrap(),
        json!({"requestId": "red-1", "applied": false, "revision": 1}),
        "a retry answers its first result"
    );
    assert_eq!(
        code(
            fixture
                .call("modelAccount.setKey", set("red-1", 0, &red, "sk-ant-other"))
                .await
        ),
        "request_reused",
        "a request id names one key"
    );
    assert_eq!(fixture.stored()[&name], KEY);
    assert_eq!(
        fixture
            .call("modelAccount.setKey", set("red-2", 0, &red, "sk-ant-late"))
            .await
            .expect_err("stale"),
        ("revision_conflict".into(), Some(json!({"revision": 1})))
    );
    assert_eq!(
        fixture.stored()[&name],
        KEY,
        "a refused change writes no key"
    );
    assert_eq!(
        fixture
            .call("modelAccount.get", json!({"groupId": red}))
            .await
            .unwrap(),
        json!({"groupId": red, "revision": 1, "keys": ["anthropic"], "fallsBackToOrganization": false})
    );
    assert_eq!(
        fixture
            .call(
                "modelAccount.clearKey",
                json!({"requestId": "red-3", "revision": 1, "groupId": red, "provider": "anthropic"}),
            )
            .await
            .unwrap(),
        json!({"requestId": "red-3", "applied": true, "revision": 2})
    );
    assert_eq!(fixture.stored().get(&name), None);
    assert_eq!(
        fixture
            .call("modelAccount.get", json!({"groupId": red}))
            .await
            .unwrap()["keys"],
        json!([])
    );
}

#[tokio::test]
async fn spec_macc_003_a_key_the_provider_refuses_is_not_saved() {
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Admin).await;
    let root = fixture.root().await;
    fixture.anthropic.refuse_key("sk-ant-revoked");
    fixture
        .anthropic
        .answer_probe("sk-ant-silent", KeyProbe::Unanswered);
    assert_eq!(
        code(
            fixture
                .call(
                    "modelAccount.setKey",
                    set("r-1", 0, &root, "sk-ant-revoked")
                )
                .await
        ),
        "model_key_rejected"
    );
    assert_eq!(
        code(
            fixture
                .call("modelAccount.setKey", set("r-2", 0, &root, "sk-ant-silent"))
                .await
        ),
        "model_provider_unanswered"
    );
    assert_eq!(fixture.stored(), json!({}));
    assert_eq!(
        fixture
            .call("modelAccount.get", json!({"groupId": root}))
            .await
            .unwrap()["revision"],
        0
    );
}

#[tokio::test]
async fn spec_macc_004_only_live_groups_and_well_formed_commands() {
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Admin).await;
    let root = fixture.root().await;
    assert_eq!(
        code(
            fixture
                .call("modelAccount.get", json!({"groupId": "grp_nobody"}))
                .await
        ),
        "group_not_found"
    );
    assert_eq!(
        code(
            fixture
                .call("modelAccount.setKey", set("r", 0, "grp_nobody", KEY))
                .await
        ),
        "group_not_found"
    );
    for params in [
        set("", 0, &root, KEY),
        set(&"r".repeat(257), 0, &root, KEY),
        set("r", 9_007_199_254_740_992, &root, KEY),
        set("r", 0, &root, ""),
        set("r", 0, &root, "sk ant"),
        set("r", 0, &root, &"k".repeat(513)),
        json!({"requestId": "r", "revision": 0, "groupId": root, "provider": "gemini", "apiKey": KEY}),
        json!({"groupId": root, "extra": 1}),
    ] {
        let method = if params.get("apiKey").is_some() {
            "modelAccount.setKey"
        } else {
            "modelAccount.get"
        };
        assert_eq!(
            code(fixture.call(method, params.clone()).await),
            "invalid_request",
            "{params}"
        );
    }
    assert_eq!(fixture.stored(), json!({}));
}

#[tokio::test]
async fn spec_macc_004_members_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Member).await;
    for (method, params) in [
        ("modelAccount.get", json!({"groupId": "grp_any"})),
        ("modelAccount.setKey", set("r", 0, "grp_any", KEY)),
        (
            "modelAccount.clearKey",
            json!({"requestId": "r", "revision": 0, "groupId": "grp_any", "provider": "openai"}),
        ),
    ] {
        assert_eq!(
            code(fixture.call(method, params).await),
            "forbidden",
            "{method}"
        );
    }
}

#[tokio::test]
async fn without_model_accounts_every_method_answers_unavailable() {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session(MembershipRole::Admin, registry(&directory)).await;
    let state = keeping(state, None);
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "modelAccount.get",
                json!({"groupId": "grp_any"})
            )
            .await
        ),
        "model_account_store_unavailable"
    );
}

struct CommitFails(Arc<TeamProfileStore>);

#[async_trait::async_trait]
impl ModelAccountStore for CommitFails {
    async fn read(&self, organization: &OrganizationId) -> Result<ModelAccounts, TeamStoreError> {
        ModelAccountStore::read(self.0.as_ref(), organization).await
    }

    async fn replayed(
        &self,
        organization: &OrganizationId,
        request: &str,
        change: &ModelAccountChange,
        fingerprint: &str,
    ) -> Result<Option<ModelAccountApplied>, TeamStoreError> {
        self.0
            .replayed(organization, request, change, fingerprint)
            .await
    }

    async fn apply(
        &self,
        _: &OrganizationId,
        _: Revision,
        _: &str,
        _: ModelAccountChange,
        _: &str,
    ) -> Result<ModelAccountApplied, TeamStoreError> {
        Err(TeamStoreError::Unavailable("refused".into()))
    }
}

#[tokio::test]
async fn spec_macc_001_a_failed_commit_puts_the_key_back() {
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Admin).await;
    let root = fixture.root().await;
    fixture
        .call("modelAccount.setKey", set("first", 0, &root, KEY))
        .await
        .unwrap();
    let private = directory.path().join("private");
    let store = Arc::new(TeamProfileStore::new(
        nessa_sql::SqlStore::sqlite(&private.join("team-profiles.sqlite3"), SCHEMA, Epoch::FIRST)
            .unwrap(),
    ));
    let kept = ModelKeys {
        accounts: Arc::new(CommitFails(store)),
        keys: Arc::new(FileModelKeys::new(fixture.keys.clone())),
        providers: vec![Arc::new(FakeGateway::new(EgressProvider::Anthropic))],
    };
    let failing = keeping(fixture.bare.clone(), Some(kept));
    let name = format!("organization/model-key:{root}:anthropic");
    assert_eq!(
        code(
            call(
                &failing,
                &fixture.session,
                "modelAccount.setKey",
                set("second", 1, &root, "sk-ant-new")
            )
            .await
        ),
        "model_account_store_unavailable"
    );
    assert_eq!(fixture.stored()[&name], KEY, "the replaced key is put back");
    assert_eq!(
        code(
            call(
                &failing,
                &fixture.session,
                "modelAccount.clearKey",
                json!({"requestId": "third", "revision": 1, "groupId": root, "provider": "anthropic"}),
            )
            .await
        ),
        "model_account_store_unavailable"
    );
    assert_eq!(fixture.stored()[&name], KEY, "the cleared key is put back");
}

#[tokio::test]
async fn spec_macc_004_an_orphaned_key_of_a_deleted_team_is_cleared() {
    use nessa_model_egress::application::{ModelKeyWriter, ProviderKey};
    let directory = tempfile::tempdir().unwrap();
    let fixture = fixture(&directory, MembershipRole::Admin).await;
    let gone = fixture.team("Gone").await;
    FileModelKeys::new(fixture.keys.clone())
        .set(
            "organization",
            &gone,
            EgressProvider::Anthropic,
            &ProviderKey::new("sk-ant-left".into()),
        )
        .await
        .unwrap();
    let listed = fixture.call("group.list", json!({})).await.unwrap();
    fixture
        .call(
            "group.delete",
            json!({"revision": listed["revision"], "groupId": gone}),
        )
        .await
        .unwrap();
    assert_eq!(
        code(
            fixture
                .call("modelAccount.setKey", set("again", 0, &gone, KEY))
                .await
        ),
        "group_not_found"
    );
    let cleared = fixture
        .call(
            "modelAccount.clearKey",
            json!({"requestId": "sweep", "revision": 0, "groupId": gone, "provider": "anthropic"}),
        )
        .await
        .unwrap();
    assert_eq!(cleared["applied"], true);
    assert_eq!(fixture.stored(), json!({}));
}
