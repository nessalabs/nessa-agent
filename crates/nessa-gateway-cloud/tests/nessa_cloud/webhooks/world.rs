use std::collections::{HashMap, VecDeque};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    Arc, Mutex, MutexGuard,
};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_sign_in::{
    application::{SignIn, SignedIn, StoreProblem},
    infrastructure::stand_in::{sign_in_of, StandInSignIns},
};
use nessa_auth_ports::application::ports::Clock;
use ring::hmac;
use tokio::sync::watch;

use crate::nessa_cloud::{
    application::{
        AuditUnavailable, CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
        CloudConnectionWatcher, CloudError, StoreError,
    },
    infrastructure::DurableNessaCloudAudit,
    webhooks::{
        application::{
            BellSilent, CannotTake, CloudInbox, GithubEventRef, HeldInbox, HeldInboxes,
            HooksTurnAdmitter, HooksVaultStore, InboxBell, InboxProblem, MadeHook,
            NessaCloudWebhooks, NewHook, NoTurn, NotOpened, RingAbout, TurnRequest, Waiting,
            WaitingWebhook, WebhookPorts, WebhookRequest, WebhookTargetResolver,
        },
        domain::{HookCreator, HookId, HookProvider, HooksState, InboxOwner, UnfinishedHook},
        infrastructure::SenderSignatures,
    },
};

pub const ACCOUNT: &str = "account_1";
pub const CHAT_A: &str = "11111111-1111-4111-8111-111111111111";
pub const CHAT_B: &str = "22222222-2222-4222-8222-222222222222";
pub const SENDER_SECRET: &str = "whsec_made-by-the-sender";
pub const START_SECONDS: u64 = 1_750_000_000;
const MOST_IN_ONE_ANSWER: usize = 3;
const NEVER: usize = usize::MAX;

pub struct Steps {
    done: AtomicUsize,
    stops_at: AtomicUsize,
    stopped: watch::Sender<bool>,
}

impl Steps {
    fn new() -> Self {
        Self {
            done: AtomicUsize::new(0),
            stops_at: AtomicUsize::new(NEVER),
            stopped: watch::Sender::new(false),
        }
    }

    async fn step(&self) {
        let at = self.done.fetch_add(1, Ordering::SeqCst);
        if at >= self.stops_at.load(Ordering::SeqCst) {
            self.stopped.send_replace(true);
            std::future::pending::<()>().await;
        }
        tokio::task::yield_now().await;
    }

    fn begins(&self, stops_at: Option<usize>) {
        self.done.store(0, Ordering::SeqCst);
        self.stops_at
            .store(stops_at.unwrap_or(NEVER), Ordering::SeqCst);
        self.stopped.send_replace(false);
    }
}

pub struct TestClock(AtomicU64);

impl TestClock {
    pub fn goes_on(&self, seconds: u64) {
        self.0.fetch_add(seconds * 1_000, Ordering::SeqCst);
    }

    pub fn goes_back(&self, seconds: u64) {
        self.0.fetch_sub(seconds * 1_000, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct CloudState {
    pub inbox: String,
    pub waiting: Vec<WaitingWebhook>,
    pub last: u64,
    pub lost_through: u64,
    pub confirmed: Vec<u64>,
    pub addresses: HashMap<String, MadeHook>,
    pub names: Vec<String>,
    pub live: Vec<HookId>,
    pub taken: u32,
    pub make_problems: VecDeque<InboxProblem>,
    pub make_answers_lost: u32,
    pub makes_bad_urls: bool,
    pub is_away: bool,
    contents: HashMap<String, Result<WebhookRequest, NotOpened>>,
}

pub struct FakeCloud {
    steps: Arc<Steps>,
    state: Mutex<CloudState>,
    rings: watch::Sender<(u64, RingAbout)>,
}

impl FakeCloud {
    pub fn state(&self) -> MutexGuard<'_, CloudState> {
        self.state.lock().unwrap()
    }

    pub fn receives(&self, hook: &str, content: Result<WebhookRequest, NotOpened>) -> u64 {
        let order = self.receives_quietly(hook, content);
        self.rings_about(RingAbout::Webhooks);
        order
    }

    pub fn rings_about(&self, about: RingAbout) {
        self.rings
            .send_modify(|(rings, last)| (*rings, *last) = (*rings + 1, about));
    }

    pub fn is_listened_to(&self) -> bool {
        self.rings.receiver_count() > 0
    }

    pub fn receives_quietly(&self, hook: &str, content: Result<WebhookRequest, NotOpened>) -> u64 {
        let mut state = self.state();
        state.last += 1;
        let order = state.last;
        let webhook = format!("webhook_{order:032x}");
        state.contents.insert(webhook.clone(), content);
        state.waiting.push(WaitingWebhook {
            webhook,
            order,
            hook: hook.to_owned(),
            received_at_ms: START_SECONDS * 1_000 + order,
            locked: String::new(),
        });
        order
    }

    pub fn gives_up_through(&self, order: u64) {
        let mut state = self.state();
        state.waiting.retain(|one| one.order > order);
        state.lost_through = order;
        state.last = state.last.max(order);
    }

    fn reachable(&self) -> Result<MutexGuard<'_, CloudState>, InboxProblem> {
        let state = self.state();
        if state.is_away {
            return Err(InboxProblem::Unreachable);
        }
        Ok(state)
    }
}

struct FakeBell(watch::Receiver<(u64, RingAbout)>);

#[async_trait]
impl InboxBell for FakeBell {
    async fn rings(&mut self) -> Result<RingAbout, BellSilent> {
        self.0.changed().await.map_err(|_| BellSilent::Lost)?;
        Ok(self.0.borrow_and_update().1)
    }
}

#[async_trait]
impl CloudInbox for FakeCloud {
    async fn take(&self, after: u64) -> Result<Waiting, InboxProblem> {
        self.steps.step().await;
        let mut state = self.reachable()?;
        state.taken += 1;
        let waiting = state.waiting.iter().filter(|one| one.order > after);
        Ok(Waiting {
            inbox: state.inbox.clone(),
            webhooks: waiting.take(MOST_IN_ONE_ANSWER).cloned().collect(),
            last: state.last,
            lost_through: state.lost_through,
        })
    }

    async fn confirm(&self, inbox: &str, through: u64) -> Result<(), InboxProblem> {
        self.steps.step().await;
        {
            let mut state = self.reachable()?;
            if state.inbox == inbox {
                state.waiting.retain(|one| one.order > through);
                state.confirmed.push(through);
            }
        }
        self.steps.step().await;
        Ok(())
    }

    async fn make_hook(&self, asked: &UnfinishedHook) -> Result<MadeHook, InboxProblem> {
        self.steps.step().await;
        let made = {
            let mut state = self.reachable()?;
            if let Some(problem) = state.make_problems.pop_front() {
                return Err(problem);
            }
            let known = state.addresses.get(&asked.request).cloned();
            let made = known.unwrap_or_else(|| {
                let number = state.addresses.len() + 1;
                let made = MadeHook {
                    hook_id: HookId::new(format!("hook_{number:032x}")).unwrap(),
                    url: format!("https://cloud.example/_api/v1/webhooks/in/{number:043}"),
                };
                state.names.push(asked.name.clone());
                state.live.push(made.hook_id.clone());
                state.addresses.insert(asked.request.clone(), made.clone());
                made
            });
            if state.make_answers_lost > 0 {
                state.make_answers_lost -= 1;
                return Err(InboxProblem::Unconfirmed);
            }
            let url = if state.makes_bad_urls {
                "nowhere".to_owned()
            } else {
                made.url
            };
            MadeHook { url, ..made }
        };
        self.steps.step().await;
        Ok(made)
    }

    async fn addresses(&self) -> Result<Vec<HookId>, InboxProblem> {
        self.steps.step().await;
        Ok(self.reachable()?.live.clone())
    }

    async fn remove_hook(&self, hook_id: &HookId) -> Result<(), InboxProblem> {
        self.steps.step().await;
        let was_there = {
            let mut state = self.reachable()?;
            let before = state.live.len();
            state.live.retain(|one| one != hook_id);
            state.live.len() != before
        };
        self.steps.step().await;
        was_there.then_some(()).ok_or(InboxProblem::Gone)
    }

    async fn bell(&self) -> Result<Box<dyn InboxBell>, InboxProblem> {
        drop(self.reachable()?);
        Ok(Box::new(FakeBell(self.rings.subscribe())))
    }

    fn new_request(&self) -> Result<String, InboxProblem> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Ok(format!("request-{}", NEXT.fetch_add(1, Ordering::SeqCst)))
    }

    fn open(&self, webhook: &WaitingWebhook) -> Result<WebhookRequest, NotOpened> {
        self.state().contents[&webhook.webhook].clone()
    }
}

pub struct FakeVault {
    steps: Arc<Steps>,
    generation: Mutex<Option<u64>>,
    saved: Mutex<HashMap<String, HooksState>>,
    pub is_full: AtomicBool,
    pub cannot_be_read: AtomicBool,
}

impl FakeVault {
    pub fn saved(&self) -> HooksState {
        self.saved_of(ACCOUNT)
    }

    pub fn saved_of(&self, account: &str) -> HooksState {
        let saved = self.saved.lock().unwrap();
        saved.get(account).cloned().unwrap_or_default()
    }

    pub fn puts_back(&self, state: HooksState) {
        let account = state.owner.as_ref().unwrap().account.clone();
        self.saved.lock().unwrap().insert(account, state);
    }

    pub fn opens(&self, generation: Option<u64>) {
        *self.generation.lock().unwrap() = generation;
    }

    fn is_open_at(&self, generation: u64) -> Result<(), StoreError> {
        let is_open = *self.generation.lock().unwrap() == Some(generation);
        is_open.then_some(()).ok_or(StoreError::Locked)
    }
}

impl CloudAccess for FakeVault {
    fn generation(&self) -> Option<u64> {
        *self.generation.lock().unwrap()
    }
}

#[async_trait]
impl HooksVaultStore for FakeVault {
    async fn load(&self, generation: u64, owner: &InboxOwner) -> Result<HooksState, StoreError> {
        self.is_open_at(generation)?;
        if self.cannot_be_read.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        Ok(self.saved_of(&owner.account).of(owner))
    }

    async fn save(&self, generation: u64, state: &HooksState) -> Result<(), StoreError> {
        self.steps.step().await;
        self.is_open_at(generation)?;
        if self.is_full.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        self.puts_back(state.clone());
        self.steps.step().await;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    pub hook_id: String,
    pub chat: String,
    pub event_id: String,
    pub text: String,
}

#[derive(Clone)]
enum Tried {
    Attempted,
    Started(String),
}

type TurnKey = (String, String, String);

pub struct FakeChats {
    steps: Arc<Steps>,
    turns: Mutex<Vec<Turn>>,
    record: Mutex<HashMap<TurnKey, Tried>>,
    pub answers: Mutex<VecDeque<NoTurn>>,
    pub always: Mutex<Option<NoTurn>>,
    pub cannot_take: Mutex<Option<CannotTake>>,
    pub issue_is_in: Mutex<Option<String>>,
    pub hangs: watch::Sender<bool>,
    pub asked: AtomicUsize,
}

impl FakeChats {
    pub fn turns(&self) -> Vec<Turn> {
        self.turns.lock().unwrap().clone()
    }

    pub fn texts(&self) -> Vec<String> {
        let turns = self.turns();
        let lines = turns.iter().map(|turn| turn.text.lines().last().unwrap());
        lines.map(str::to_owned).collect()
    }
}

#[async_trait]
impl HooksTurnAdmitter for FakeChats {
    async fn can_take(&self, _: &HookCreator, _: &str) -> Result<(), CannotTake> {
        let cannot = *self.cannot_take.lock().unwrap();
        cannot.map_or(Ok(()), Err)
    }

    async fn admit_turn(&self, turn: TurnRequest<'_>) -> Result<String, NoTurn> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.steps.step().await;
        let refused = *self.always.lock().unwrap();
        let refused = refused.or_else(|| self.answers.lock().unwrap().pop_front());
        if let Some(refused) = refused {
            return Err(refused);
        }
        let key = (
            turn.hook_id.as_str().to_owned(),
            turn.conversation_id.to_owned(),
            turn.event_id.to_owned(),
        );
        let earlier = self.record.lock().unwrap().get(&key).cloned();
        match earlier {
            Some(Tried::Attempted) => return Err(NoTurn::Unconfirmed),
            Some(Tried::Started(text)) if text == turn.text => return Ok("again".to_owned()),
            Some(Tried::Started(_)) => return Err(NoTurn::EventIdReused),
            None => {}
        }
        let tried = Tried::Attempted;
        self.record.lock().unwrap().insert(key.clone(), tried);
        self.steps.step().await;
        self.turns.lock().unwrap().push(Turn {
            hook_id: turn.hook_id.as_str().to_owned(),
            chat: turn.conversation_id.to_owned(),
            event_id: turn.event_id.to_owned(),
            text: turn.text.to_owned(),
        });
        self.steps.step().await;
        let started = Tried::Started(turn.text.to_owned());
        self.record.lock().unwrap().insert(key, started);
        let mut hangs = self.hangs.subscribe();
        let _ = hangs.wait_for(|hangs| !hangs).await;
        self.steps.step().await;
        Ok("started".to_owned())
    }
}

#[async_trait]
impl WebhookTargetResolver for FakeChats {
    async fn resolve_github_conversation(
        &self,
        _: &HookCreator,
        _: &[GithubEventRef],
    ) -> Option<String> {
        self.issue_is_in.lock().unwrap().clone()
    }
}

type Refusal = fn(&CloudAuditEvent) -> bool;

pub struct FakeAudit {
    steps: Arc<Steps>,
    pub told: Mutex<Vec<CloudAuditEvent>>,
    pub refuses: Mutex<Option<Refusal>>,
    writer: DurableNessaCloudAudit,
    pub directory: tempfile::TempDir,
}

#[async_trait]
impl CloudAudit for FakeAudit {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        self.steps.step().await;
        let refuses = *self.refuses.lock().unwrap();
        if refuses.is_some_and(|refuses| refuses(&record.event)) {
            return Err(AuditUnavailable);
        }
        self.writer.record(record).await?;
        self.told.lock().unwrap().push(record.event.clone());
        self.steps.step().await;
        Ok(())
    }
}

struct Inboxes {
    signed_in: Arc<SignedIn>,
    cloud: Arc<FakeCloud>,
}

#[async_trait]
impl HeldInboxes for Inboxes {
    async fn holds(&self) -> Result<Option<HeldInbox>, CloudError> {
        let pass = self
            .signed_in
            .pass()
            .await
            .map_err(|problem| match problem {
                StoreProblem::Locked => CloudError::VaultLocked,
                _ => CloudError::StorageUnavailable,
            })?;
        let Some(holding) = pass.and_then(|pass| pass.holds().ok()) else {
            return Ok(None);
        };
        let session = holding.pass().session().clone();
        Ok(Some(HeldInbox {
            holding,
            owner: InboxOwner {
                account: session.account,
                device: session.device,
            },
            inbox: self.cloud.clone(),
        }))
    }
}

pub struct World {
    pub steps: Arc<Steps>,
    pub cloud: Arc<FakeCloud>,
    pub vault: Arc<FakeVault>,
    pub chats: Arc<FakeChats>,
    pub audit: Arc<FakeAudit>,
    pub clock: Arc<TestClock>,
}

pub struct Life {
    pub hooks: Arc<NessaCloudWebhooks>,
    pub sign_ins: Arc<StandInSignIns>,
    pub signed_in: Arc<SignedIn>,
}

pub fn person(account: &str) -> SignIn {
    sign_in_of(account, "device_1")
}

pub fn caller() -> CloudCaller {
    CloudCaller {
        organization_id: "org_local".to_owned(),
        principal_id: "owner_1".to_owned(),
        credential_id: "credential_1".to_owned(),
    }
}

pub fn github_hook() -> NewHook {
    NewHook {
        label: "Ann's pull requests".to_owned(),
        provider: HookProvider::Github,
        conversation_id: CHAT_A.to_owned(),
    }
}

pub fn hmac_hex(secret: &str, body: &[u8]) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    hex::encode(hmac::sign(&key, body).as_ref())
}

pub fn github(event_id: Option<&str>, action: &str) -> Result<WebhookRequest, NotOpened> {
    let body = serde_json::json!({
        "action": action,
        "repository": { "full_name": "nessalabs/nessa-agent" },
        "issue": { "number": 7, "title": action },
    });
    let body = serde_json::to_vec(&body).unwrap();
    let signature = format!("sha256={}", hmac_hex(SENDER_SECRET, &body));
    let mut headers = vec![
        ("x-github-event".to_owned(), b"issues".to_vec()),
        ("x-hub-signature-256".to_owned(), signature.into_bytes()),
    ];
    if let Some(id) = event_id {
        headers.push(("x-github-delivery".to_owned(), id.as_bytes().to_vec()));
    }
    Ok(WebhookRequest { headers, body })
}

pub fn badly_signed() -> Result<WebhookRequest, NotOpened> {
    let mut request = github(None, "forged")?;
    request.body.push(b' ');
    Ok(request)
}

impl World {
    pub fn new() -> Self {
        let steps = Arc::new(Steps::new());
        let clock = Arc::new(TestClock(AtomicU64::new(START_SECONDS * 1_000)));
        let directory = tempfile::tempdir().unwrap();
        let writer = DurableNessaCloudAudit::new(directory.path().join("audit"), clock.clone());
        Self {
            cloud: Arc::new(FakeCloud {
                steps: steps.clone(),
                state: Mutex::new(CloudState {
                    inbox: format!("inbox_{:032x}", 1),
                    waiting: Vec::new(),
                    last: 0,
                    lost_through: 0,
                    confirmed: Vec::new(),
                    addresses: HashMap::new(),
                    names: Vec::new(),
                    live: Vec::new(),
                    taken: 0,
                    make_problems: VecDeque::new(),
                    make_answers_lost: 0,
                    makes_bad_urls: false,
                    is_away: false,
                    contents: HashMap::new(),
                }),
                rings: watch::Sender::new((0, RingAbout::Anything)),
            }),
            vault: Arc::new(FakeVault {
                steps: steps.clone(),
                generation: Mutex::new(Some(1)),
                saved: Mutex::default(),
                is_full: AtomicBool::new(false),
                cannot_be_read: AtomicBool::new(false),
            }),
            chats: Arc::new(FakeChats {
                steps: steps.clone(),
                turns: Mutex::default(),
                record: Mutex::default(),
                answers: Mutex::default(),
                always: Mutex::default(),
                cannot_take: Mutex::default(),
                issue_is_in: Mutex::default(),
                hangs: watch::Sender::new(false),
                asked: AtomicUsize::new(0),
            }),
            audit: Arc::new(FakeAudit {
                steps: steps.clone(),
                told: Mutex::default(),
                refuses: Mutex::new(None),
                writer,
                directory,
            }),
            clock,
            steps,
        }
    }

    pub fn starts(&self) -> Life {
        let sign_ins = Arc::new(StandInSignIns::of(Some(person(ACCOUNT))));
        sign_ins.opens(self.vault.generation());
        let signed_in = Arc::new(SignedIn::new(sign_ins.clone()));
        let hooks = NessaCloudWebhooks::new(WebhookPorts {
            access: self.vault.clone(),
            inboxes: Arc::new(Inboxes {
                signed_in: signed_in.clone(),
                cloud: self.cloud.clone(),
            }),
            store: self.vault.clone(),
            signatures: Arc::new(SenderSignatures::new(None)),
            admitter: self.chats.clone(),
            audit: self.audit.clone(),
            clock: self.clock.clone(),
        });
        hooks.set_target_resolver(self.chats.clone());
        hooks.connection_changed();
        Life {
            hooks,
            sign_ins,
            signed_in,
        }
    }

    pub fn lives<Work: AsyncFnOnce(Life)>(&self, stops_at: Option<usize>, work: Work) -> bool {
        self.steps.begins(stops_at);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap();
        let mut stopped = self.steps.stopped.subscribe();
        runtime.block_on(async {
            tokio::select! {
                biased;
                _ = stopped.wait_for(|stopped| *stopped) => true,
                () = work(self.starts()) => false,
            }
        })
    }

    pub fn with_a_hook() -> (Self, String) {
        let world = Self::new();
        world.lives(None, async |life| {
            let made = life.hooks.create_hook(caller(), github_hook());
            let made = made.await.unwrap();
            let secret = SENDER_SECRET.to_owned();
            let hook = made.hook.hook_id().as_str();
            let given = life.hooks.set_signing_secret(caller(), hook, secret);
            given.await.unwrap();
        });
        let hook = world.vault.saved().hooks[0].hook_id().as_str().to_owned();
        world.audit.told.lock().unwrap().clear();
        (world, hook)
    }

    pub fn is_settled(&self) -> bool {
        let saved = self.vault.saved();
        self.cloud.state().waiting.is_empty() && !saved.has_loose_ends()
    }

    pub async fn settles(&self) {
        waits_until("nothing waits any more", || self.is_settled()).await;
    }
}

pub async fn waits_until(what: &str, is_so: impl Fn() -> bool) {
    for _ in 0..200_000 {
        if is_so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("never came to be: {what}");
}
