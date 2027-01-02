use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::application::ports::{
    AccessError, AccessReader, AccessSnapshot, Clock, PortFuture,
};
use nessa_auth::domain::{
    Action, AudienceId, Credential, CredentialId, Grant, Membership, MembershipId, MembershipRole,
    MembershipStatus, OrganizationId, Owner, PrincipalId, Resource, ResourceId,
    MAX_IDENTIFIER_BYTES,
};
use nessa_contract_people::limits::MAX_SHARE_PAGE;
use nessa_contract_people::methods::{GrantsList, GrantsRevoke, GrantsSet};
use nessa_conversation::application::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, ConversationAccessPolicyEvaluator,
    ConversationCaller, ConversationError, ConversationFuture, ConversationRepository,
    GrantedShare, HeldGrant, PublishedReview, ReceiverAuthority, ReviewBoard, RevisionHold,
    ShareGrant, ShareGrantChange, ShareGrantList, ShareGrantReceipt, ShareGrantTransition,
    ShareGrants, MAX_DRIVE_GRANTS_PER_CONVERSATION, MAX_POLICY_REVISION,
    MAX_SHARE_GRANTS_PER_CONVERSATION,
};
use nessa_conversation::domain::{
    Capabilities, Conversation, ConversationDeletion, Creation, ReceiverBinding, ShareAccess,
    ToolPolicy, ToolPreset, ToolRules,
};
use nessa_conversation_stores::conversation_test_support::{access_policy, access_policy_ref};
use nessa_conversation_stores::infrastructure::LocalConversationStore;
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person, SignedIn};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{
    ChatGrant, ChatGrants, ChatGrantsArea, ChatRevoke, WebhookGrants, WhoReaches,
};
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
use nessa_protocol::protocol::ResponseFrame;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_session_view::fence_capture::{FenceCapture, FenceCaptureError};
use nessa_session_view::read_scope::ReadRefusal;
use nessa_types::agents::AgentId;
use serde_json::{json, Value};

const CHAT: &str = "00000000-0000-4000-8000-000000000001";
const NOBODYS: &str = "00000000-0000-4000-8000-000000000002";
const KAIS: &str = "00000000-0000-4000-8000-000000000003";
const DELETED: &str = "00000000-0000-4000-8000-000000000004";

fn principal(id: &str) -> PrincipalId {
    PrincipalId::new(id).unwrap()
}

fn organization() -> OrganizationId {
    OrganizationId::new("acme").unwrap()
}

fn gateway() -> Resource {
    Resource::new(organization(), ResourceId::new("gateway").unwrap())
}

fn chat(id: &str) -> ConversationId {
    ConversationId::new(id).unwrap()
}

fn conversation(id: &str, by: &str) -> Conversation {
    let owner = Owner::person(organization(), principal(by));
    let made = Creation::new(owner, principal(by), "panel".into(), "create".into(), 1);
    Conversation::new(
        chat(id),
        made.unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    )
}

fn ada() -> Caller {
    owner(person("ada", "acme"))
}

#[derive(Default)]
struct Devices {
    asking: Mutex<Option<ReceiverBinding>>,
    asks_as_phone: bool,
    unreadable: Option<(&'static str, ReadRefusal)>,
}

fn paired(credential: &str, by: &str, active: bool) -> ReceiverBinding {
    ReceiverBinding {
        receiver_id: format!("{credential}-device"),
        credential_id: CredentialId::new(credential).unwrap(),
        organization_id: organization(),
        owner_id: principal(by),
        access_epoch: 1,
        active,
    }
}

impl ReceiverAuthority for Devices {
    fn resolve<'a>(
        &'a self,
        credential: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        Box::pin(async move {
            let refusal = self.unreadable.as_ref();
            if let Some((_, refusal)) = refusal.filter(|(of, _)| *of == credential.as_str()) {
                return Err(*refusal);
            }
            Ok(match credential.as_str() {
                "phone" | "tablet" => Some(paired(credential.as_str(), "ada", true)),
                "gone" => Some(paired("gone", "ada", false)),
                "stranger" => Some(paired("stranger", "kai", true)),
                "credential-ada" => self.asking.lock().unwrap().clone(),
                _ => None,
            })
        })
    }

    fn paired_device<'a>(
        &'a self,
        credential: &'a CredentialId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<ReceiverBinding>, ReadRefusal>> + Send + 'a>>
    {
        Box::pin(async move {
            if self.asks_as_phone {
                return Ok(None);
            }
            self.resolve(credential).await
        })
    }
}

struct Credentials(SignedIn);

impl AccessReader for Credentials {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        Box::pin(async move {
            if credential.as_str() == "nobody" {
                return Err(AccessError::InvalidCredential);
            }
            let mut snapshot = self.0.read(credential).await?;
            let who = principal(&format!("reader-{}", credential.as_str()));
            let grants = nessa_types::permissions::person_and(&[]);
            let grants = grants
                .into_iter()
                .map(|action| Grant::new(Action::new(action).unwrap(), gateway()));
            snapshot.credential = Credential::new(
                credential.clone(),
                who.clone(),
                organization(),
                AudienceId::new("gateway").unwrap(),
                1,
                u64::MAX,
                grants.collect(),
            )
            .unwrap();
            snapshot.membership = Membership::new(
                MembershipId::new("reader").unwrap(),
                who,
                organization(),
                MembershipRole::Member,
                MembershipStatus::Active,
            );
            Ok(snapshot)
        })
    }
}

#[derive(Default)]
struct Reviews(AtomicU64);

#[async_trait]
impl ReviewBoard for Reviews {
    fn current(&self) -> (u64, Vec<PublishedReview>) {
        (0, Vec::new())
    }

    fn is_current(&self, _: u64, _: u64) -> bool {
        true
    }

    async fn wait_after(&self, _: u64) {}

    fn visibility(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    fn recheck_visibility(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    async fn wait_for_visibility(&self, _: u64) {}
}

#[derive(Default)]
struct Inventory(AtomicU64);

#[async_trait]
impl FenceCapture for Inventory {
    async fn capture(&self) -> Result<(), FenceCaptureError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

struct Now;

impl Clock for Now {
    fn unix_milliseconds(&self) -> u64 {
        static TICK: AtomicU64 = AtomicU64::new(1_000);
        TICK.fetch_add(1, Ordering::SeqCst)
    }
}

struct World {
    _folder: tempfile::TempDir,
    store: Arc<LocalConversationStore>,
    devices: Devices,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    grants: Option<Arc<dyn ShareGrants>>,
    webhooks: Option<Arc<Hooks>>,
}

#[derive(Default)]
struct ReachesTold(std::sync::atomic::AtomicUsize);

impl ReachesTold {
    fn times(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl WhoReaches for ReachesTold {
    fn may_have_changed(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

struct Asked {
    area: ChatGrantsArea,
    store: Arc<LocalConversationStore>,
    reviews: Arc<Reviews>,
    reaches: Arc<ReachesTold>,
    inventory: Arc<Inventory>,
    _folder: tempfile::TempDir,
}

impl World {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("conversations");
        nessa_local_storage::create_directory(&place).unwrap();
        let store = LocalConversationStore::open(&place.join("metadata.sqlite3")).unwrap();
        let store = Arc::new(store.with_access_policy(access_policy()));
        store.create(conversation(CHAT, "ada")).await.unwrap();
        store.create(conversation(KAIS, "kai")).await.unwrap();
        Self {
            _folder: folder,
            store,
            devices: Devices::default(),
            policy: access_policy(),
            grants: None,
            webhooks: None,
        }
    }

    fn asks(self) -> Asked {
        let reviews = Arc::new(Reviews::default());
        let reaches = Arc::new(ReachesTold::default());
        let inventory = Arc::new(Inventory::default());
        let grants = self.grants.unwrap_or_else(|| self.store.clone());
        let webhooks = self.webhooks;
        let area = ChatGrantsArea {
            grants: Some(Arc::new(ChatGrants {
                conversations: self.store.clone(),
                devices: Arc::new(self.devices),
                grants,
                access: Arc::new(Credentials(SignedIn::now(
                    "reader",
                    "acme",
                    MembershipRole::Member,
                ))),
                gateway: gateway(),
                policy: self.policy,
                inventory: Some(inventory.clone()),
            })),
            webhooks: webhooks.map(|webhooks| webhooks as Arc<dyn WebhookGrants>),
            reviews: Some(reviews.clone()),
            clock: Arc::new(Now),
            reaches: Some(reaches.clone()),
        };
        Asked {
            area,
            store: self.store,
            reviews,
            reaches,
            inventory,
            _folder: self._folder,
        }
    }
}

fn naming(request: &str, chat: &str, credential: &str) -> Value {
    json!({"requestId": request, "sessionId": chat, "credentialId": credential})
}

fn with(mut params: Value, more: Value) -> Value {
    for (key, value) in more.as_object().unwrap() {
        params[key] = value.clone();
    }
    params
}

fn reading(request: &str, chat: &str, credential: &str) -> Value {
    with(
        naming(request, chat, credential),
        json!({"capabilities": ["read"]}),
    )
}

fn driving(request: &str, credential: &str, policy: Value) -> Value {
    let drive = json!({"capabilities": ["read", "comment", "drive"], "policy": policy});
    with(naming(request, CHAT, credential), drive)
}

impl Asked {
    async fn share(&self, params: Value) -> Result<Value, Said> {
        ask::<GrantsSet>(&self.area, &ada(), params).await
    }

    async fn unshare(&self, params: Value) -> Result<Value, Said> {
        ask::<GrantsRevoke>(&self.area, &ada(), params).await
    }

    async fn page(&self, more: Value) -> Result<Value, Said> {
        let whole = json!({"sessionId": CHAT, "limit": MAX_SHARE_PAGE});
        ask::<GrantsList>(&self.area, &ada(), with(whole, more)).await
    }

    async fn listed(&self) -> Vec<Value> {
        let page = self.page(json!({})).await.unwrap();
        page["items"].as_array().unwrap().clone()
    }

    async fn of(&self, credential: &str) -> Value {
        let listed = self.listed().await;
        let named = listed.iter().find(|one| one["credentialId"] == credential);
        named.expect("a grant").clone()
    }
}

fn nothing<T>(code: &'static str) -> Result<T, Said> {
    Err((Happened::Nothing, code, None))
}

#[tokio::test]
async fn a_chat_is_shared_listed_changed_and_unshared() {
    let here = World::new().await.asks();
    let shared = here.share(reading("one", CHAT, "phone")).await.unwrap();
    assert_eq!(shared["requestId"], "one");
    assert_eq!(shared["applied"], true);
    assert_eq!(here.reviews.visibility(), 1);
    let phone = here.of("phone").await;
    assert_eq!(phone["capabilities"], json!(["read"]));
    assert_eq!(phone["revision"], shared["revision"]);
    assert!(phone.get("policy").is_none());

    let rules = json!({"allow": ["Read", "Grep"], "deny": ["Bash(rm -rf:*)"]});
    let drives = driving("two", "tablet", rules.clone());
    let first = here.share(drives).await.unwrap()["revision"].clone();
    assert_eq!(here.of("tablet").await["policy"], rules);
    let same = here.share(driving("three", "tablet", rules)).await.unwrap();
    assert_eq!(same["applied"], false);
    assert_eq!(same["revision"], first);
    assert_eq!(here.reviews.visibility(), 2);
    for preset in ["read_only_tools", "no_shell", "ask_everything", "all"] {
        let policy = json!({"preset": preset});
        let changed = here.share(driving(preset, "tablet", policy.clone())).await;
        assert!(changed.unwrap()["revision"].as_u64() > first.as_u64());
        assert_eq!(here.of("tablet").await["policy"], policy);
    }
    assert_eq!(here.of("phone").await, phone);

    let ended = here.unshare(naming("four", CHAT, "phone")).await.unwrap();
    assert_eq!(ended, json!({"requestId": "four", "applied": true}));
    let again = here.unshare(naming("five", CHAT, "phone")).await.unwrap();
    assert_eq!(again["applied"], false);
    assert_eq!(here.listed().await.len(), 1);
    assert_eq!(here.inventory.0.load(Ordering::SeqCst), 9);
}

#[tokio::test]
async fn the_grant_names_who_the_credential_is() {
    let here = World::new().await.asks();
    here.share(reading("one", CHAT, "phone")).await.unwrap();
    let kept = here.store.grants(&chat(CHAT)).await.unwrap().grants;
    assert_eq!(kept[0].principal_id, principal("reader-phone"));
    assert_eq!(kept[0].receiver_id.as_deref(), Some("phone-device"));
}

#[tokio::test]
async fn a_party_the_owner_cannot_share_with_is_refused() {
    let here = World::new().await.asks();
    for credential in ["stranger", "gone", "nobody"] {
        let refused = here.share(reading("one", CHAT, credential)).await;
        assert_eq!(refused, nothing("device_not_paired"), "{credential}");
    }
    for target in ["phone", "stranger", "nobody"] {
        for id in [NOBODYS, KAIS] {
            let refused = here.share(reading("two", id, target)).await;
            assert_eq!(refused, nothing("session_not_found"), "{target} {id}");
        }
    }
    let kais = json!({"sessionId": KAIS});
    assert_eq!(here.page(kais).await, nothing("session_not_found"));
    let refused = here.unshare(naming("three", KAIS, "phone")).await;
    assert_eq!(refused, nothing("session_not_found"));
    assert!(here.listed().await.is_empty());
    assert_eq!(here.reviews.visibility(), 0);
}

#[tokio::test]
async fn a_deleted_chat_takes_no_new_share_and_still_lets_one_go() {
    let world = World::new().await;
    let store = world.store.clone();
    store.create(conversation(DELETED, "ada")).await.unwrap();
    let here = world.asks();
    here.share(reading("one", DELETED, "phone")).await.unwrap();
    let deleted = ConversationDeletion::new(
        organization(),
        principal("ada"),
        "panel".into(),
        "delete".into(),
        2,
    );
    let deleted = store.record_deletion(&chat(DELETED), deleted.unwrap());
    deleted.await.unwrap();
    let refused = here.share(reading("two", DELETED, "tablet")).await;
    assert_eq!(refused, nothing("session_deleted"));
    let ended = here.unshare(naming("three", DELETED, "phone")).await;
    assert_eq!(ended.unwrap()["applied"], true);
}

#[tokio::test]
async fn a_change_built_on_an_older_grant_changes_nothing() {
    let here = World::new().await.asks();
    let on = |request: &str, revision: &Value| {
        let expected = json!({"ifRevision": revision});
        with(reading(request, CHAT, "phone"), expected)
    };
    let first = here.share(reading("one", CHAT, "phone")).await.unwrap();
    let first = first["revision"].clone();
    let comment = json!({"capabilities": ["read", "comment"]});
    let second = here.share(with(on("two", &first), comment)).await.unwrap();
    let second = second["revision"].clone();
    let before = here.listed().await;
    let stale = here.share(on("three", &first)).await;
    assert_eq!(stale, nothing("revision_moved"));
    let ending = |request: &str, revision: Value| {
        let expected = json!({"ifRevision": revision});
        with(naming(request, CHAT, "phone"), expected)
    };
    let stale = here.unshare(ending("four", first)).await;
    assert_eq!(stale, nothing("revision_moved"));
    let past = json!(MAX_POLICY_REVISION + 1);
    assert_eq!(
        here.share(on("five", &past)).await,
        nothing("invalid_request")
    );
    let past = here.unshare(ending("six", past)).await;
    assert_eq!(past, nothing("invalid_request"));
    assert_eq!(here.listed().await, before);
    here.unshare(ending("seven", second)).await.unwrap();
    assert!(here.listed().await.is_empty());
}

#[tokio::test]
async fn capabilities_and_a_policy_that_do_not_fit_are_refused() {
    let here = World::new().await.asks();
    let longest = "x".repeat(ToolRules::MAX_RULE_BYTES);
    let many = vec!["Read"; ToolRules::MAX_RULES + 1];
    let drive = ["read", "comment", "drive"];
    for terms in [
        json!({"capabilities": drive}),
        json!({"capabilities": ["drive"], "policy": {"preset": "all"}}),
        json!({"capabilities": ["read"], "policy": {"preset": "no_shell"}}),
        json!({"capabilities": ["read", "comment"], "policy": {"preset": "all"}}),
        json!({"capabilities": drive, "policy": {"allow": [], "deny": many}}),
        json!({"capabilities": drive, "policy": {"allow": [], "deny": []}}),
        json!({"capabilities": drive, "policy": {"allow": [format!("{longest}x")], "deny": []}}),
        json!({"capabilities": drive, "policy": {"allow": [" Read"], "deny": []}}),
        json!({"capabilities": drive, "policy": {"allow": ["Read"]}}),
        json!({"capabilities": drive, "policy": {"preset": "all", "deny": []}}),
        json!({"capabilities": drive, "policy": {}}),
    ] {
        let params = with(naming("one", CHAT, "phone"), terms.clone());
        let refused = here.share(params).await;
        assert_eq!(refused, nothing("invalid_request"), "{terms}");
    }
    let hosts = json!({"preset": "all", "commandHosts": ["devbox"]});
    let hosts = driving("two", "phone", hosts);
    assert!(
        serde_json::from_value::<nessa_contract_people::shapes::GrantsSetParams>(hosts).is_err()
    );
    assert!(here.listed().await.is_empty());
    let longest = json!({"allow": [longest], "deny": []});
    here.share(driving("one", "phone", longest)).await.unwrap();
}

#[tokio::test]
async fn ids_and_cursors_that_are_none_are_refused() {
    let here = World::new().await.asks();
    for (id, credential) in [("no chat", "phone"), (CHAT, " ")] {
        let refused = here.share(reading("one", id, credential)).await;
        assert_eq!(refused, nothing("invalid_request"));
        let refused = here.unshare(naming("two", id, credential)).await;
        assert_eq!(refused, nothing("invalid_request"));
    }
    let cursor = |at: u64, id: &str| json!({"after": {"grantedAtMs": at, "credentialId": id}});
    for more in [
        json!({"sessionId": "no chat"}),
        json!({"limit": 0}),
        json!({"limit": MAX_SHARE_PAGE + 1}),
        cursor(1, " "),
        cursor(MAX_POLICY_REVISION + 1, "phone"),
    ] {
        let refused = here.page(more.clone()).await;
        assert_eq!(refused, nothing("invalid_request"), "{more}");
    }
}

#[tokio::test]
async fn spec_ophone_002_a_phone_shares_its_owners_chats() {
    let mut world = World::new().await;
    world.devices.asking = Mutex::new(Some(paired("credential-ada", "ada", true)));
    world.devices.asks_as_phone = true;
    let here = world.asks();
    let shared = here.share(reading("one", CHAT, "tablet")).await;
    assert!(shared.is_ok(), "{shared:?}");
    let page = here.page(json!({"sessionId": CHAT})).await;
    assert!(page.is_ok(), "{page:?}");
    let anothers = here.share(reading("two", KAIS, "tablet")).await;
    assert_eq!(anothers, nothing("session_not_found"));
}

#[tokio::test]
async fn a_paired_device_shares_nothing_whatever_it_names() {
    let mut world = World::new().await;
    world.devices.asking = Mutex::new(Some(paired("credential-ada", "ada", true)));
    let policy = Some(ToolPolicy::preset(ToolPreset::All));
    let drive = ShareAccess::new(Capabilities::drive(), policy).unwrap();
    let held = world.store.change(ShareGrantChange {
        transition: ShareGrantTransition::Grant(drive),
        conversation_id: chat(CHAT),
        principal_id: Some(principal("ada")),
        receiver_id: Some("credential-ada-device".into()),
        credential_id: CredentialId::new("credential-ada").unwrap(),
        expected_policy_revision: None,
        initiator: ConversationCaller::signed_in(ada().session(), "held".into()),
        at_ms: 1,
    });
    assert!(held.await.unwrap().applied);
    let here = world.asks();
    for id in [CHAT, KAIS, NOBODYS] {
        let shared = here.share(reading("one", id, "phone")).await;
        assert_eq!(shared, nothing("not_allowed"), "{id}");
        let ended = here.unshare(naming("two", id, "phone")).await;
        assert_eq!(ended, nothing("not_allowed"), "{id}");
        let page = here.page(json!({"sessionId": id})).await;
        assert_eq!(page, nothing("not_allowed"), "{id}");
    }
}

#[tokio::test]
async fn an_unreadable_pairing_stops_the_request() {
    for (refusal, code) in [
        (ReadRefusal::Unauthorized, "not_signed_in"),
        (ReadRefusal::Unverifiable, "unavailable"),
        (ReadRefusal::Forbidden, "not_allowed"),
    ] {
        let mut world = World::new().await;
        world.devices.unreadable = Some(("credential-ada", refusal));
        let here = world.asks();
        let refused = here.share(reading("one", CHAT, "phone")).await;
        assert_eq!(refused, nothing(code));
        assert_eq!(here.page(json!({})).await, nothing(code));
    }
}

struct Except {
    action: AccessAction,
    answers: AccessDecision,
}

impl ConversationAccessPolicyEvaluator for Except {
    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
        if ask.action == self.action {
            return self.answers.clone();
        }
        access_policy_ref().evaluate(ask)
    }
}

#[tokio::test]
async fn a_share_the_policy_refuses_names_the_rules_and_an_undecided_one_does_not() {
    let mut world = World::new().await;
    world.policy = Arc::new(Except {
        action: AccessAction::Drive,
        answers: AccessDecision::Deny(AccessDenial::Forbidden {
            policies: vec!["no.drivers".into()],
        }),
    });
    let here = world.asks();
    let policy = json!({"preset": "all"});
    let refused = here.share(driving("one", "phone", policy.clone())).await;
    let rules = Some(json!({"policies": ["no.drivers"]}));
    assert_eq!(
        refused,
        Err((Happened::Nothing, "capabilities_refused", rules))
    );
    assert!(here.listed().await.is_empty());

    let mut world = World::new().await;
    world.policy = Arc::new(Except {
        action: AccessAction::Share,
        answers: AccessDecision::Deny(AccessDenial::Unavailable),
    });
    let here = world.asks();
    let (_, code, _) = here.share(reading("one", CHAT, "phone")).await.unwrap_err();
    assert_eq!(code, "unavailable");
    assert!(here.listed().await.is_empty());
}

struct Kept {
    grants: Option<Vec<ShareGrant>>,
}

impl ShareGrants for Kept {
    fn held_grant<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
    ) -> ConversationFuture<'a, Option<HeldGrant>> {
        Box::pin(async { Ok(None) })
    }

    fn change(&self, _: ShareGrantChange) -> ConversationFuture<'_, ShareGrantReceipt> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }

    fn grants<'a>(&'a self, _: &'a ConversationId) -> ConversationFuture<'a, ShareGrantList> {
        Box::pin(async {
            let grants = self.grants.clone().ok_or(ConversationError::Metadata)?;
            Ok(ShareGrantList {
                grants,
                change_revision: MAX_POLICY_REVISION,
            })
        })
    }

    fn policy_at<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, Option<ToolPolicy>> {
        Box::pin(async { Ok(None) })
    }

    fn hold_revision<'a>(
        &'a self,
        _: &'a ConversationId,
        _: &'a str,
        _: u64,
    ) -> ConversationFuture<'a, RevisionHold> {
        Box::pin(async { Ok(RevisionHold::vacant()) })
    }
}

#[tokio::test]
async fn a_store_that_fails_may_have_shared() {
    let mut world = World::new().await;
    world.grants = Some(Arc::new(Kept { grants: None }));
    let here = world.asks();
    let unknown = Err((Happened::Unknown, "unavailable", None::<Value>));
    let shared = here.share(reading("one", CHAT, "phone")).await;
    assert_eq!(shared, unknown);
    let ended = here.unshare(naming("two", CHAT, "phone")).await;
    assert_eq!(ended, unknown);
    assert_eq!(here.page(json!({})).await, unknown);
    assert_eq!(here.reviews.visibility(), 0);
}

#[tokio::test]
async fn a_gateway_without_chats_says_so() {
    let area = ChatGrantsArea {
        grants: None,
        webhooks: None,
        reviews: None,
        clock: Arc::new(Now),
        reaches: None,
    };
    let without = || nothing::<Value>("not_supported");
    let share = reading("one", CHAT, "phone");
    let shared = ask::<GrantsSet>(&area, &ada(), share).await;
    assert_eq!(shared, without());
    let unshare = naming("one", CHAT, "phone");
    let ended = ask::<GrantsRevoke>(&area, &ada(), unshare).await;
    assert_eq!(ended, without());
    let list = json!({"sessionId": CHAT, "limit": 1});
    let page = ask::<GrantsList>(&area, &ada(), list).await;
    assert_eq!(page, without());
}

#[tokio::test]
async fn chat_grant_set_and_revoke_notify_who_reaches() {
    let here = World::new().await.asks();
    assert_eq!(here.reaches.times(), 0);
    let shared = here.share(reading("one", CHAT, "phone")).await;
    assert!(shared.is_ok(), "{shared:?}");
    assert_eq!(here.reaches.times(), 1);
    let revoked = here.unshare(naming("two", CHAT, "phone")).await;
    assert!(revoked.is_ok(), "{revoked:?}");
    assert_eq!(here.reaches.times(), 2);
}

fn granted(number: u64, at: u64, access: &ShareAccess) -> ShareGrant {
    let tag = format!("{number:02}");
    let quotes = "\"".repeat(MAX_IDENTIFIER_BYTES - tag.len());
    ShareGrant {
        conversation_id: chat(CHAT),
        principal_id: principal(&format!("grantee-{number}")),
        receiver_id: Some(format!("receiver-{number}")),
        credential_id: CredentialId::new(format!("{tag}{quotes}")).unwrap(),
        access: access.clone(),
        policy_revision: MAX_POLICY_REVISION,
        granted_at_ms: at,
    }
}

async fn keeping(grants: Vec<ShareGrant>) -> Asked {
    let mut world = World::new().await;
    world.grants = Some(Arc::new(Kept {
        grants: Some(grants),
    }));
    world.asks()
}

#[tokio::test]
async fn a_full_page_of_the_largest_grants_fits_one_frame() {
    let pattern = vec!["\"".repeat(ToolRules::MAX_RULE_BYTES); ToolRules::MAX_RULES];
    let policy = ToolPolicy::rules(ToolRules::new(pattern.clone(), pattern).unwrap());
    let drive = ShareAccess::new(Capabilities::drive(), Some(policy)).unwrap();
    let grants = (0..=MAX_SHARE_PAGE as u64).map(|n| granted(n, MAX_POLICY_REVISION, &drive));
    let here = keeping(grants.collect()).await;
    let page = here.page(json!({})).await.unwrap();
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), MAX_SHARE_PAGE);
    let last = &items[MAX_SHARE_PAGE - 1]["credentialId"];
    assert_eq!(&page["next"]["credentialId"], last);
    let frame = ResponseFrame::success(&"\"".repeat(256), &page).unwrap();
    let size = serde_json::to_string(&frame).unwrap().len();
    assert!(size <= MAX_PAYLOAD_BYTES as usize, "{size}");
}

#[tokio::test]
async fn pages_go_on_after_their_cursor_until_the_last() {
    let comment = ShareAccess::new(Capabilities::comment(), None).unwrap();
    let times = [10, 10, 22, 23, 24];
    let grants = times.into_iter().enumerate();
    let grants = grants.map(|(n, at)| granted(n as u64, at, &comment));
    let here = keeping(grants.collect()).await;
    let mut seen = Vec::new();
    let mut more = json!({"limit": 2});
    for left in [2, 1, 0] {
        let page = here.page(more).await.unwrap();
        assert_eq!(page["changeRevision"], MAX_POLICY_REVISION);
        seen.extend(page["items"].as_array().unwrap().clone());
        assert_eq!(page.get("next").is_some(), left > 0);
        more = json!({"limit": 2, "after": page["next"]});
    }
    let names = seen.iter().map(|one| one["credentialId"].as_str().unwrap());
    assert_eq!(names.clone().collect::<BTreeSet<_>>().len(), 5);
    assert!(names.is_sorted());
    let between = json!({"after": {"grantedAtMs": 10, "credentialId": "m"}});
    let after = here.page(between).await.unwrap();
    assert_eq!(after["items"].as_array().unwrap().len(), 3);
    let past = json!({"after": {"grantedAtMs": 25, "credentialId": "a"}});
    let after = here.page(past).await.unwrap();
    assert_eq!(after["items"], json!([]));
    assert!(after.get("next").is_none());
}

#[derive(Debug, PartialEq)]
enum Told {
    Shared(String),
    Unshared(String),
}

#[derive(Default)]
struct Hooks {
    unreadable: bool,
    told: Mutex<Vec<Told>>,
}

#[async_trait]
impl WebhookGrants for Hooks {
    async fn is_webhook(&self, credential: &CredentialId) -> Result<bool, ConversationError> {
        if self.unreadable {
            return Err(ConversationError::Metadata);
        }
        Ok(credential.as_str() == "hook")
    }

    async fn share(
        &self,
        _: Arc<ChatGrants>,
        grant: ChatGrant,
    ) -> Result<GrantedShare, ConversationError> {
        let told = Told::Shared(grant.credential.as_str().to_owned());
        self.told.lock().unwrap().push(told);
        Ok(GrantedShare {
            applied: true,
            policy_revision: 7,
        })
    }

    async fn unshare(
        &self,
        grants: Arc<ChatGrants>,
        revoke: ChatRevoke,
    ) -> Result<bool, ConversationError> {
        let told = Told::Unshared(revoke.credential.as_str().to_owned());
        self.told.lock().unwrap().push(told);
        grants.unshare(revoke).await?;
        Ok(true)
    }
}

#[tokio::test]
async fn a_webhook_is_shared_with_through_its_registration() {
    let hooks = Arc::new(Hooks::default());
    let mut world = World::new().await;
    world.webhooks = Some(hooks.clone());
    let here = world.asks();
    let shared = here.share(reading("one", CHAT, "hook")).await.unwrap();
    assert_eq!(shared["revision"], 7);
    here.share(reading("two", CHAT, "phone")).await.unwrap();
    here.unshare(naming("three", CHAT, "hook")).await.unwrap();
    here.unshare(naming("four", CHAT, "phone")).await.unwrap();
    let told = [Told::Shared("hook".into()), Told::Unshared("hook".into())];
    assert_eq!(*hooks.told.lock().unwrap(), told);
    assert_eq!(here.reviews.visibility(), 4);

    let refused = here.share(reading("five", KAIS, "hook")).await;
    assert_eq!(refused, nothing("session_not_found"));
    let refused = here.unshare(naming("six", KAIS, "hook")).await;
    assert_eq!(refused, nothing("session_not_found"));
    assert_eq!(hooks.told.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn webhooks_that_cannot_be_read_change_nothing() {
    let mut world = World::new().await;
    world.webhooks = Some(Arc::new(Hooks {
        unreadable: true,
        told: Mutex::default(),
    }));
    let here = world.asks();
    let unread = nothing("unavailable");
    assert_eq!(here.share(reading("one", CHAT, "phone")).await, unread);
    assert_eq!(here.unshare(naming("two", CHAT, "phone")).await, unread);
    assert!(here.listed().await.is_empty());
}

#[test]
fn the_schema_states_the_bounds_the_domain_keeps() {
    let schema = nessa_contract_people::schema::SCHEMA_JSON;
    let schema: Value = serde_json::from_str(schema).unwrap();
    let shapes = &schema["$defs"];
    for list in ["allow", "deny"] {
        let list = &shapes["SessionToolPolicy"]["properties"][list];
        assert_eq!(list["maxItems"], ToolRules::MAX_RULES);
        assert_eq!(list["items"]["x-utf8MaxBytes"], ToolRules::MAX_RULE_BYTES);
        assert_eq!(list["items"]["maxLength"], ToolRules::MAX_RULE_BYTES);
    }
    let asked = &shapes["GrantsListParams"]["properties"];
    assert_eq!(asked["limit"]["maximum"], MAX_SHARE_PAGE);
    let page = &shapes["GrantsListResult"];
    assert_eq!(page["properties"]["items"]["maxItems"], MAX_SHARE_PAGE);
    assert_eq!(page["x-maxGrants"], MAX_SHARE_GRANTS_PER_CONVERSATION);
    let revision = &page["properties"]["changeRevision"]["maximum"];
    assert_eq!(revision, MAX_POLICY_REVISION);
    const {
        assert!(MAX_SHARE_GRANTS_PER_CONVERSATION > MAX_SHARE_PAGE as i64);
        assert!(MAX_DRIVE_GRANTS_PER_CONVERSATION <= MAX_SHARE_GRANTS_PER_CONVERSATION);
    }
}
