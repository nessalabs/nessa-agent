#![cfg(unix)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    Agent37Connect, Agent37Disconnect, Agent37GetStatus, BoatCancelSignIn, BoatConnect,
    BoatDisconnect, BoatGetStatus, BoatSignIn as SignIn, BoxesGetProvider, BoxesSetProvider,
};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::workspaces::application::{
    Agent37Enrollment, BoatAuthorization, BoatSignIn, BoatTokens, BoxCloud, ChoiceCause,
    CloudChoice, GrantFailure, PendingCallback, RecoveryAudit, RecoveryEvent, Settings,
    SignInCallbacks, Workspaces,
};
use nessa_gateway_machines::workspaces::domain::{
    Agent37Connection, BoatConnection, BoatGrant, Cloud, CloudConnection, Failure, MadeFrom,
    PublicOrigin,
};
use nessa_gateway_machines::CloudAccountsArea;
use serde_json::{json, Value};
use workspace_sdk::{domain::machines::MachineError, ports::IMachines};
use zeroize::Zeroizing;

struct Kept {
    saved: Mutex<Option<CloudConnection>>,
    reads: Mutex<Option<Failure>>,
    writes: Mutex<Option<Failure>>,
    generation: Mutex<Option<Failure>>,
}

impl Kept {
    fn of(saved: Option<CloudConnection>) -> Arc<Self> {
        Arc::new(Self {
            saved: Mutex::new(saved),
            reads: Mutex::default(),
            writes: Mutex::default(),
            generation: Mutex::default(),
        })
    }
}

fn refusal(of: &Mutex<Option<Failure>>) -> Result<(), Failure> {
    of.lock().unwrap().map_or(Ok(()), Err)
}

#[async_trait]
impl Settings for Kept {
    async fn read(&self) -> Result<CloudConnection, Failure> {
        refusal(&self.reads)?;
        let saved = self.saved.lock().unwrap().clone();
        saved.ok_or(Failure::NotConfigured)
    }

    fn generation(&self) -> Result<u64, Failure> {
        refusal(&self.generation)?;
        Ok(1)
    }

    async fn save(&self, _: u64, connection: CloudConnection) -> Result<(), Failure> {
        refusal(&self.writes)?;
        *self.saved.lock().unwrap() = Some(connection);
        Ok(())
    }

    async fn clear(&self) -> Result<(), Failure> {
        refusal(&self.writes)?;
        *self.saved.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Accepts(Mutex<Option<Failure>>);

#[async_trait]
impl BoxCloud for Accepts {
    async fn validate(&self, _: &CloudConnection) -> Result<(), Failure> {
        refusal(&self.0)
    }

    fn machines(
        &self,
        _: &CloudConnection,
        _: &MadeFrom,
    ) -> Result<Arc<dyn IMachines>, MachineError> {
        unreachable!()
    }

    fn new_box(&self, connection: &CloudConnection) -> MadeFrom {
        connection.new_box(None)
    }

    async fn publish(
        &self,
        _: &CloudConnection,
        _: &str,
        _: u16,
    ) -> Result<Option<PublicOrigin>, MachineError> {
        unreachable!()
    }
}

struct Chosen {
    cloud: Mutex<Option<Cloud>>,
    reads: Mutex<Option<Failure>>,
    writes: Mutex<Option<Failure>>,
}

#[async_trait]
impl CloudChoice for Chosen {
    async fn read(&self) -> Result<Option<Cloud>, Failure> {
        refusal(&self.reads)?;
        Ok(*self.cloud.lock().unwrap())
    }

    async fn save(&self, cloud: Option<Cloud>) -> Result<(), Failure> {
        refusal(&self.writes)?;
        *self.cloud.lock().unwrap() = cloud;
        Ok(())
    }
}

#[derive(Default)]
struct Recorded(Mutex<Vec<RecoveryEvent>>, Mutex<Option<Failure>>);

impl RecoveryAudit for Recorded {
    fn record(&self, event: &RecoveryEvent) -> Result<(), Failure> {
        refusal(&self.1)?;
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }
}

struct Enrolls;

#[async_trait]
impl Agent37Enrollment for Enrolls {
    async fn connection(&self, key: Zeroizing<String>) -> Result<Agent37Connection, Failure> {
        Agent37Connection::new(
            key.to_string(),
            b"private".to_vec(),
            "ssh-ed25519 AAAA nessa".to_owned(),
            "nessa-runtime@1".to_owned(),
        )
    }
}

struct Boat(bool);

#[async_trait]
impl BoatAuthorization for Boat {
    fn authorize_url(&self, _: &str, _: &str, _: &str) -> Option<String> {
        self.0.then(|| "https://boat.test/authorize".to_owned())
    }

    fn issuer(&self) -> String {
        "https://boat.test".to_owned()
    }

    async fn exchange(&self, _: &str, _: &str, _: &str) -> Result<BoatTokens, GrantFailure> {
        unreachable!()
    }

    async fn refresh(&self, _: &str) -> Result<BoatTokens, GrantFailure> {
        unreachable!()
    }

    async fn revoke(&self, _: &str) {}

    async fn login(&self, _: &str) -> Result<String, GrantFailure> {
        unreachable!()
    }
}

struct Browser(bool);

#[async_trait]
impl SignInCallbacks for Browser {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCallback>> {
        if self.0 {
            Ok(Box::new(Nobody))
        } else {
            Err(std::io::Error::other("no port"))
        }
    }
}

struct Nobody;

#[async_trait]
impl PendingCallback for Nobody {
    fn redirect_uri(&self) -> String {
        "http://localhost:5555/callback".to_owned()
    }

    async fn arrived(
        &mut self,
    ) -> Option<(
        nessa_gateway_machines::workspaces::application::CallbackQuery,
        tokio::sync::oneshot::Sender<nessa_gateway_machines::workspaces::application::CallbackPage>,
    )> {
        std::future::pending().await
    }
}

struct World {
    boat: Arc<Kept>,
    agent37: Arc<Kept>,
    provider: Arc<Accepts>,
    choice: Arc<Chosen>,
    recorded: Arc<Recorded>,
    area: CloudAccountsArea,
}

struct Offers {
    image: bool,
    boat_app: bool,
    port: bool,
    enrolls: bool,
}

const ALL: Offers = Offers {
    image: true,
    boat_app: true,
    port: true,
    enrolls: true,
};

fn boat_token() -> CloudConnection {
    let image = "bsh_image".to_owned();
    let saved = BoatConnection::new("token".to_owned(), "nessa".to_owned(), image);
    CloudConnection::Boat(saved.unwrap())
}

fn boat_grant() -> CloudConnection {
    let CloudConnection::Boat(saved) = boat_token() else {
        unreachable!()
    };
    let grant = BoatGrant::new("refresh".to_owned(), u64::MAX, "ada".to_owned());
    CloudConnection::Boat(saved.with_grant(grant.unwrap()))
}

async fn agent37_key() -> CloudConnection {
    let key = Zeroizing::new("sk_live_1".to_owned());
    CloudConnection::Agent37(Enrolls.connection(key).await.unwrap())
}

fn world(boat: Option<CloudConnection>, agent37: Option<CloudConnection>, offers: Offers) -> World {
    let boat = Kept::of(boat);
    let agent37 = Kept::of(agent37);
    let provider = Arc::new(Accepts::default());
    let recorded = Arc::new(Recorded::default());
    let choice = Arc::new(Chosen {
        cloud: Mutex::default(),
        reads: Mutex::default(),
        writes: Mutex::default(),
    });
    let mut workspaces = Workspaces::new(boat.clone(), provider.clone(), recorded.clone())
        .with_image(offers.image.then_some("bsh_image"))
        .with_cloud(
            Cloud::Agent37,
            agent37.clone(),
            provider.clone(),
            choice.clone(),
        );
    if offers.enrolls {
        workspaces = workspaces.with_agent37_enrollment(Arc::new(Enrolls));
    }
    let sign_in = BoatSignIn::new(
        Arc::new(Boat(offers.boat_app)),
        Arc::new(Browser(offers.port)),
        workspaces.clone(),
    );
    let workspaces = workspaces.with_boat_sign_in(Arc::new(sign_in));
    World {
        boat,
        agent37,
        provider,
        choice,
        recorded,
        area: CloudAccountsArea { workspaces },
    }
}

fn caller() -> Caller {
    owner(person("ada", "o1"))
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Unknown, code, None))
}

fn fails(of: &Mutex<Option<Failure>>, failure: Failure) {
    *of.lock().unwrap() = Some(failure);
}

#[test]
fn every_method_of_the_cloud_accounts_has_its_handler() {
    let routes = world(None, None, ALL).area.routes();
    let manifest = include_str!("../../../protocol/product/manifest.json");
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    for name in manifest["methods"].as_object().unwrap().keys() {
        let own = name.starts_with("boat.")
            || name.starts_with("agent37.")
            || ["boxes.getProvider", "boxes.setProvider"].contains(&name.as_str());
        assert_eq!(routes.answers(name), own, "{name}");
    }
}

#[tokio::test]
async fn boats_state_names_how_it_was_connected_and_never_the_token() {
    let status = |world: World| async move {
        let status = ask::<BoatGetStatus>(&world.area, &caller(), json!({})).await;
        status.unwrap()
    };
    assert_eq!(
        status(world(None, None, ALL)).await,
        json!({ "state": "disconnected", "signInAvailable": true })
    );
    let connected = |more: Value| {
        let mut all = json!({
            "state": "connected",
            "environment": "nessa",
            "image": "bsh_image",
            "signInAvailable": true,
        });
        all.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        all
    };
    assert_eq!(
        status(world(Some(boat_token()), None, ALL)).await,
        connected(json!({ "via": "token" }))
    );
    assert_eq!(
        status(world(Some(boat_grant()), None, ALL)).await,
        connected(json!({ "via": "signIn", "login": "ada" }))
    );
    let locked = world(None, None, ALL);
    fails(&locked.boat.reads, Failure::Locked);
    assert_eq!(status(locked).await["state"], "locked");
}

#[tokio::test]
async fn a_boat_state_that_cannot_be_read_is_refused() {
    for (failure, code) in [
        (Failure::Storage, "unavailable"),
        (Failure::Provider, "boat_unreachable"),
    ] {
        let world = world(None, None, ALL);
        fails(&world.boat.reads, failure);
        let status = ask::<BoatGetStatus>(&world.area, &caller(), json!({})).await;
        assert_eq!(status, nothing(code));
        let cancelled = ask::<BoatCancelSignIn>(&world.area, &caller(), json!({})).await;
        assert_eq!(cancelled, unknown(code));
    }
    let mixed = world(Some(agent37_key().await), None, ALL);
    let status = ask::<BoatGetStatus>(&mixed.area, &caller(), json!({})).await;
    assert_eq!(status, nothing("unavailable"));
}

#[tokio::test]
async fn a_boat_token_is_saved_once_boat_takes_it() {
    let world = world(None, None, ALL);
    let token = json!({ "token": "token" });
    let saved = ask::<BoatConnect>(&world.area, &caller(), token).await;
    let saved = saved.unwrap();
    assert_eq!(saved["state"], "connected");
    assert_eq!(saved["via"], "token");
    assert!(world.boat.saved.lock().unwrap().is_some());
}

#[tokio::test]
async fn a_boat_token_that_is_not_saved_says_why_and_whether_it_may_be() {
    let token = || json!({ "token": "token" });
    for (failure, refusal) in [
        (Failure::Provider, unknown("boat_unreachable")),
        (Failure::Missing, nothing("boat_resource_missing")),
        (
            Failure::EnvironmentUnavailable,
            unknown("boat_environment_blocks_credentials"),
        ),
        (Failure::InvalidInput, nothing("invalid_request")),
    ] {
        let world = world(None, None, ALL);
        fails(&world.provider.0, failure);
        let refused = ask::<BoatConnect>(&world.area, &caller(), token()).await;
        assert_eq!(refused, refusal);
        assert!(world.boat.saved.lock().unwrap().is_none());
    }
    let unbuilt = world(
        None,
        None,
        Offers {
            image: false,
            ..ALL
        },
    );
    let refused = ask::<BoatConnect>(&unbuilt.area, &caller(), token()).await;
    assert_eq!(refused, nothing("unavailable"));
    let locked = world(None, None, ALL);
    fails(&locked.boat.generation, Failure::Locked);
    let refused = ask::<BoatConnect>(&locked.area, &caller(), token()).await;
    assert_eq!(refused, unknown("vault_locked"));
    let lost = world(None, None, ALL);
    fails(&lost.boat.writes, Failure::Storage);
    let refused = ask::<BoatConnect>(&lost.area, &caller(), token()).await;
    assert_eq!(refused, unknown("unavailable"));
    let unread = world(None, None, ALL);
    fails(&unread.boat.reads, Failure::Storage);
    let refused = ask::<BoatConnect>(&unread.area, &caller(), token()).await;
    assert_eq!(refused, unknown("unavailable"));
    assert!(unread.boat.saved.lock().unwrap().is_some());
}

#[tokio::test]
async fn signing_in_to_boat_waits_with_the_page_to_open_until_it_is_cancelled() {
    let world = world(None, None, ALL);
    let by = caller();
    let waiting = ask::<SignIn>(&world.area, &by, json!({})).await.unwrap();
    assert_eq!(
        waiting["signIn"],
        json!({ "state": "waiting", "url": "https://boat.test/authorize" })
    );
    let cancelled = ask::<BoatCancelSignIn>(&world.area, &by, json!({})).await;
    assert_eq!(cancelled.unwrap().get("signIn"), None);
}

#[tokio::test]
async fn a_boat_sign_in_that_cannot_start_says_why() {
    let start =
        |world: World| async move { ask::<SignIn>(&world.area, &caller(), json!({})).await };
    let no_app = Offers {
        boat_app: false,
        ..ALL
    };
    let refused = start(world(None, None, no_app)).await;
    assert_eq!(refused, nothing("boat_sign_in_unavailable"));
    let no_port = Offers { port: false, ..ALL };
    let refused = start(world(None, None, no_port)).await;
    assert_eq!(refused, nothing("boat_unreachable"));
    let locked = world(None, None, ALL);
    fails(&locked.boat.generation, Failure::Locked);
    assert_eq!(start(locked).await, nothing("vault_locked"));
}

#[tokio::test]
async fn boat_is_disconnected_or_may_have_been() {
    let world = world(Some(boat_token()), None, ALL);
    let by = caller();
    fails(&world.boat.writes, Failure::Locked);
    let refused = ask::<BoatDisconnect>(&world.area, &by, json!({})).await;
    assert_eq!(refused, nothing("vault_locked"));
    fails(&world.boat.writes, Failure::Storage);
    let refused = ask::<BoatDisconnect>(&world.area, &by, json!({})).await;
    assert_eq!(refused, unknown("unavailable"));
    *world.boat.writes.lock().unwrap() = None;
    let gone = ask::<BoatDisconnect>(&world.area, &by, json!({})).await;
    assert_eq!(gone.unwrap()["state"], "disconnected");
}

#[tokio::test]
async fn an_agent37_key_is_saved_with_its_template_and_never_answered() {
    let world = world(None, None, ALL);
    let by = caller();
    let before = ask::<Agent37GetStatus>(&world.area, &by, json!({})).await;
    assert_eq!(before.unwrap(), json!({ "state": "disconnected" }));
    let saved = ask::<Agent37Connect>(&world.area, &by, json!({ "key": "sk_live_1" })).await;
    let connected = json!({ "state": "connected", "template": "nessa-runtime@1" });
    assert_eq!(saved.unwrap(), connected);
    fails(&world.agent37.reads, Failure::Locked);
    let locked = ask::<Agent37GetStatus>(&world.area, &by, json!({})).await;
    assert_eq!(locked.unwrap(), json!({ "state": "locked" }));
    fails(&world.agent37.reads, Failure::Storage);
    let unread = ask::<Agent37GetStatus>(&world.area, &by, json!({})).await;
    assert_eq!(unread, nothing("unavailable"));
}

#[tokio::test]
async fn an_agent37_key_that_is_not_saved_says_why_and_whether_it_may_be() {
    let key = || json!({ "key": "sk_live_1" });
    for (failure, refusal) in [
        (Failure::Provider, unknown("agent37_unreachable")),
        (Failure::Missing, unknown("agent37_resource_missing")),
        (
            Failure::EnvironmentUnavailable,
            unknown("agent37_unavailable"),
        ),
        (Failure::WorkerUnavailable, nothing("agent37_unavailable")),
        (Failure::InvalidInput, nothing("invalid_request")),
    ] {
        let world = world(None, None, ALL);
        fails(&world.provider.0, failure);
        let refused = ask::<Agent37Connect>(&world.area, &caller(), key()).await;
        assert_eq!(refused, refusal);
        assert!(world.agent37.saved.lock().unwrap().is_none());
    }
    let closed = Offers {
        enrolls: false,
        ..ALL
    };
    let closed = world(None, None, closed);
    let refused = ask::<Agent37Connect>(&closed.area, &caller(), key()).await;
    assert_eq!(refused, nothing("agent37_not_connected"));
    let locked = world(None, None, ALL);
    fails(&locked.agent37.generation, Failure::Locked);
    let refused = ask::<Agent37Connect>(&locked.area, &caller(), key()).await;
    assert_eq!(refused, unknown("vault_locked"));
    let lost = world(None, None, ALL);
    fails(&lost.agent37.writes, Failure::Storage);
    let refused = ask::<Agent37Connect>(&lost.area, &caller(), key()).await;
    assert_eq!(refused, unknown("unavailable"));
}

#[tokio::test]
async fn spec_projplace_003_the_choice_goes_only_once_the_connection_is_gone() {
    let world = world(Some(boat_token()), Some(agent37_key().await), ALL);
    let by = caller();
    let default = || ask::<BoxesGetProvider>(&world.area, &by, json!({}));
    let leave = || ask::<Agent37Disconnect>(&world.area, &by, json!({}));
    let agent37 = json!({ "cloud": "agent37" });
    ask::<BoxesSetProvider>(&world.area, &by, agent37.clone())
        .await
        .unwrap();
    fails(&world.agent37.writes, Failure::Locked);
    assert_eq!(leave().await, nothing("vault_locked"));
    assert_eq!(default().await.unwrap(), agent37);
    assert_eq!(world.recorded.0.lock().unwrap().len(), 1);
    *world.agent37.writes.lock().unwrap() = None;

    fails(&world.choice.writes, Failure::Storage);
    assert_eq!(leave().await, unknown("unavailable"));
    assert!(world.agent37.saved.lock().unwrap().is_none());
    *world.choice.writes.lock().unwrap() = None;
    assert_eq!(leave().await.unwrap(), json!({ "state": "disconnected" }));
    assert_eq!(default().await.unwrap(), json!({ "cloud": "boat" }));
    let recorded = world.recorded.0.lock().unwrap();
    assert!(recorded
        .iter()
        .all(|RecoveryEvent::CloudChosen { by, .. }| by == "ada"));
}

#[tokio::test]
async fn spec_projplace_003_the_only_connected_cloud_is_the_default_until_someone_chooses() {
    let world = world(None, Some(agent37_key().await), ALL);
    let by = caller();
    let default = || ask::<BoxesGetProvider>(&world.area, &by, json!({}));
    let agent37 = json!({ "cloud": "agent37" });
    let boat = json!({ "cloud": "boat" });
    assert_eq!(default().await.unwrap(), agent37);
    fails(&world.boat.reads, Failure::Locked);
    assert_eq!(default().await.unwrap(), boat);
    *world.boat.reads.lock().unwrap() = None;
    *world.boat.saved.lock().unwrap() = Some(boat_token());
    assert_eq!(default().await.unwrap(), boat);

    let chosen = ask::<BoxesSetProvider>(&world.area, &by, boat.clone()).await;
    assert_eq!(chosen.unwrap(), boat);
    *world.boat.saved.lock().unwrap() = None;
    assert_eq!(default().await.unwrap(), boat);
}

#[tokio::test]
async fn spec_projplace_003_a_record_that_fails_keeps_no_connection() {
    let world = world(None, Some(agent37_key().await), ALL);
    let by = caller();
    fails(&world.recorded.1, Failure::Storage);
    let left = ask::<Agent37Disconnect>(&world.area, &by, json!({})).await;
    assert_eq!(left, unknown("unavailable"));
    assert!(world.agent37.saved.lock().unwrap().is_none());
}

#[tokio::test]
async fn spec_projplace_003_a_record_that_fails_keeps_no_choice() {
    let world = world(Some(boat_token()), Some(agent37_key().await), ALL);
    let by = caller();
    let agent37 = json!({ "cloud": "agent37" });
    ask::<BoxesSetProvider>(&world.area, &by, agent37)
        .await
        .unwrap();
    fails(&world.recorded.1, Failure::Storage);
    let left = ask::<Agent37Disconnect>(&world.area, &by, json!({})).await;
    assert_eq!(left, unknown("unavailable"));
    let now = ask::<BoxesGetProvider>(&world.area, &by, json!({})).await;
    assert_eq!(now.unwrap(), json!({ "cloud": "boat" }));
}

#[tokio::test]
async fn spec_projplace_003_leaving_a_cloud_forgets_the_choice_of_it() {
    let world = world(Some(boat_token()), Some(agent37_key().await), ALL);
    let by = caller();
    let boat = json!({ "cloud": "boat" });
    ask::<BoxesSetProvider>(&world.area, &by, boat)
        .await
        .unwrap();
    ask::<BoatDisconnect>(&world.area, &by, json!({}))
        .await
        .unwrap();
    let now = ask::<BoxesGetProvider>(&world.area, &by, json!({})).await;
    assert_eq!(now.unwrap(), json!({ "cloud": "agent37" }));
    ask::<Agent37Disconnect>(&world.area, &by, json!({}))
        .await
        .unwrap();
    let now = ask::<BoxesGetProvider>(&world.area, &by, json!({})).await;
    assert_eq!(now.unwrap(), json!({ "cloud": "boat" }));

    let recorded = world.recorded.0.lock().unwrap();
    let moves: Vec<_> = recorded
        .iter()
        .map(
            |RecoveryEvent::CloudChosen {
                 before,
                 after,
                 cause,
                 ..
             }| (*before, *after, *cause),
        )
        .collect();
    assert_eq!(
        moves,
        [
            (Cloud::Boat, Cloud::Boat, ChoiceCause::Chosen),
            (Cloud::Boat, Cloud::Agent37, ChoiceCause::Disconnected),
            (Cloud::Agent37, Cloud::Boat, ChoiceCause::Disconnected),
        ]
    );
}

#[tokio::test]
async fn a_cloud_is_chosen_only_while_it_is_connected() {
    let world = world(Some(boat_token()), None, ALL);
    let by = caller();
    let agent37 = || json!({ "cloud": "agent37" });
    let refused = ask::<BoxesSetProvider>(&world.area, &by, agent37()).await;
    assert_eq!(refused, nothing("box_provider_not_connected"));
    fails(&world.boat.reads, Failure::NotConfigured);
    let boat = json!({ "cloud": "boat" });
    let refused = ask::<BoxesSetProvider>(&world.area, &by, boat).await;
    assert_eq!(refused, unknown("box_provider_not_connected"));
    fails(&world.agent37.reads, Failure::Locked);
    let refused = ask::<BoxesSetProvider>(&world.area, &by, agent37()).await;
    assert_eq!(refused, nothing("vault_locked"));
    fails(&world.agent37.reads, Failure::Provider);
    let refused = ask::<BoxesSetProvider>(&world.area, &by, agent37()).await;
    assert_eq!(refused, nothing("unavailable"));
    *world.agent37.reads.lock().unwrap() = None;
    *world.agent37.saved.lock().unwrap() = Some(agent37_key().await);
    fails(&world.choice.writes, Failure::Storage);
    let refused = ask::<BoxesSetProvider>(&world.area, &by, agent37()).await;
    assert_eq!(refused, unknown("unavailable"));
    fails(&world.choice.reads, Failure::Storage);
    let unread = ask::<BoxesGetProvider>(&world.area, &by, json!({})).await;
    assert_eq!(unread, nothing("unavailable"));
}
