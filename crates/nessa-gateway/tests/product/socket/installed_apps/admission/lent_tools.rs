use super::*;

async fn lending_a_terminal(may: PluginRight) -> (Gateway, ProductRouteState, Arc<OneTerminal>) {
    use nessa_contract_desk::methods::{TerminalsClose, TerminalsRename};

    let tools = json!([
        {
            "name": "name-it",
            "description": "Name the terminal",
            "call": { "method": "terminals.rename", "at": "terminalId" },
            "input": { "title": { "type": "string", "description": "Its name" } },
        },
        {
            "name": "close-this",
            "description": "Close one terminal",
            "call": {
                "method": "terminals.close",
                "params": { "terminalId": OPEN_TERMINAL },
            },
        },
        {
            "name": "watch",
            "description": "Follow the chats",
            "call": { "method": "sessions.followList" },
        },
        {
            "name": "people",
            "description": "A call no plugin may make",
            "call": { "method": "people.list" },
        },
    ]);
    let gateway = with_an_app_lending(may, &[], Some(tools)).await;
    let terminal = Arc::new(OneTerminal::default());
    let routes = Routes::new()
        .on::<TerminalsRename, _>(&terminal)
        .on::<TerminalsClose, _>(&terminal);
    let state = gateway.started_unchecked().with_areas(routes);
    (gateway, state, terminal)
}

async fn app_principal(gateway: &Gateway, state: &ProductRouteState) -> PrincipalId {
    let evidence = CredentialEvidence::new(gateway.secret.clone().into_bytes()).unwrap();
    let Some(Ok(app)) = crate::product::app_session::authenticate(state, &evidence).await
    else {
        panic!("the app signs in");
    };
    app.app_identity().context().principal_id().clone()
}

#[tokio::test]
async fn spec_lent_003_a_use_is_the_plugins_own_call_with_what_it_fixed() {
    use crate::product::lent_tools::{tests as lent, UseRefused};
    use nessa_app_package::InputRefused;

    let (gateway, state, terminal) =
        lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
    let principal = app_principal(&gateway, &state).await;
    let phone = |at| lent::phone(at, &principal);
    let told = || terminal.told.load(std::sync::atomic::Ordering::SeqCst);
    let named = json!({ "title": "x" });
    let at = Some(OPEN_TERMINAL);
    let used = lent::uses(&state, phone(at), "notes/name-it", named.clone()).await;
    assert_eq!(used, Ok(json!({})));
    let used = lent::uses(&state, phone(None), "notes/close-this", json!({})).await;
    assert_eq!(used, Ok(json!({})));
    assert_eq!(told(), 2);

    let elsewhere = json!({ "title": "x", "terminalId": "another" });
    let one = "terminalId".to_owned();
    for (at, name, added, refused) in [
        (None, "notes/name-it", named.clone(), UseRefused::NotLent),
        (at, "notes/nothing", json!({}), UseRefused::NotLent),
        (
            at,
            "notes/name-it",
            elsewhere,
            UseRefused::Input(InputRefused::NotTaken(one)),
        ),
    ] {
        assert_eq!(lent::uses(&state, phone(at), name, added).await, Err(refused));
    }
    for (name, code) in [("notes/watch", "not_allowed"), ("notes/people", "not_allowed")] {
        let used = lent::uses(&state, phone(at), name, json!({})).await;
        assert!(
            matches!(&used, Err(UseRefused::Call { code: said, .. }) if said == code),
            "{used:?}"
        );
    }
    gateway.turn_off();
    let used = lent::uses(&state, phone(at), "notes/name-it", named).await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
        "{used:?}"
    );
    assert_eq!(told(), 2);
    assert_eq!(
        calls_kept(&gateway.journal.settled(8).await),
        [
            (SessionEvent::Allowed, "terminals.rename".to_owned()),
            (SessionEvent::Allowed, "terminals.close".to_owned()),
            (SessionEvent::Denied, "sessions.followList".to_owned()),
            (SessionEvent::Denied, "people.list".to_owned()),
        ]
    );
}

#[derive(Default)]
struct TapsAsked(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl Handle<nessa_contract_machines::methods::SimulatorsTap> for TapsAsked {
    async fn handle(
        &self,
        _caller: &Caller,
        params: nessa_contract_machines::shapes::SimulatorTapParams,
    ) -> Result<nessa_contract_machines::shapes::SimulatorSpot, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
    {
        self.0.lock().unwrap().push(params.request_id);
        Ok(nessa_contract_machines::shapes::SimulatorSpot { x: 0, y: 0 })
    }
}

#[tokio::test]
async fn spec_lent_003_each_use_names_its_own_request() {
    use crate::product::lent_tools::tests as lent;
    use nessa_contract_machines::methods::SimulatorsTap;

    let text = |what: &str| json!({ "type": "string", "description": what });
    let tool = |name: &str, input: Value| {
        json!({
            "name": name,
            "description": "Tap something",
            "call": { "method": "simulators.tap", "at": "simulatorId" },
            "input": input,
        })
    };
    let tools = json!([
        tool("tap", json!({ "elementId": text("What to tap") })),
        tool(
            "tap-once",
            json!({ "elementId": text("What to tap"), "requestId": text("Which tap") }),
        ),
    ]);
    let right = PluginRight::SimulatorsChangeEverywhere;
    let gateway = with_an_app_lending(right, &[], Some(tools)).await;
    let taps = Arc::new(TapsAsked::default());
    let routes = Routes::new().on::<SimulatorsTap, _>(&taps);
    let state = gateway.started_unchecked().with_areas(routes);
    let principal = app_principal(&gateway, &state).await;
    let named = json!({ "elementId": "e2", "requestId": "mine" });
    for (name, added) in [
        ("notes/tap", json!({ "elementId": "e2" })),
        ("notes/tap", json!({ "elementId": "e2" })),
        ("notes/tap-once", named),
    ] {
        let phone = lent::phone(Some("A-PHONE"), &principal);
        let used = lent::uses(&state, phone, name, added).await;
        assert_eq!(used, Ok(json!({ "x": 0, "y": 0 })));
    }
    let asked = taps.0.lock().unwrap().clone();
    assert_eq!(asked.len(), 3);
    assert_ne!(asked[0], asked[1]);
    assert_eq!(asked[2], "mine");
}

#[tokio::test]
async fn spec_lent_004_a_use_is_recorded_first_or_not_made() {
    use crate::product::lent_tools::{tests as lent, UseRefused};

    let (gateway, state, terminal) =
        lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
    let principal = app_principal(&gateway, &state).await;
    let phone = || lent::phone(Some(OPEN_TERMINAL), &principal);
    let named = json!({ "title": "secret words" });
    lent::uses(&state, phone(), "notes/name-it", named.clone())
        .await
        .unwrap();
    let records = gateway.journal.settled(1).await;
    let kept = &records[0];
    assert_eq!(kept.event, SessionEvent::Allowed);
    assert_eq!(kept.method.as_deref(), Some("terminals.rename"));
    let app = kept.app.as_ref().unwrap();
    assert_eq!(app.acts_for.as_str(), "owner");
    assert_eq!(kept.target.as_deref(), Some(OPEN_TERMINAL));
    let asked = kept.asked_by.as_ref().unwrap();
    assert_eq!((asked.chat.as_str(), asked.tool.as_str()), (lent::CHAT, "notes/name-it"));
    assert!(!format!("{records:?}").contains("secret words"));

    gateway
        .journal
        .broken
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let used = lent::uses(&state, phone(), "notes/name-it", named).await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "audit_unavailable"),
        "{used:?}"
    );
    assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn spec_lent_004_a_use_whose_companion_or_agent_is_gone_by_admission_is_denied() {
    use crate::product::lent_tools::{tests as lent, UseRefused};
    use crate::product::session_journal::MayGoOn;

    let (gateway, state, terminal) =
        lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
    let principal = app_principal(&gateway, &state).await;
    for (code, said) in [
        ("not_lent", UseRefused::NotLent),
        ("unavailable", UseRefused::Unavailable),
    ] {
        let phone = lent::phone(Some(OPEN_TERMINAL), &principal);
        let named = json!({ "title": "x" });
        let gone = move || -> MayGoOn { Box::pin(async move { Err(code) }) };
        let used = lent::uses_while(&state, phone, "notes/name-it", named, gone).await;
        assert_eq!(used, Err(said));
    }
    assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 0);
    let denied = || (SessionEvent::Denied, "terminals.rename".to_owned());
    assert_eq!(calls_kept(&gateway.journal.settled(4).await), [denied(), denied()]);
}

#[tokio::test]
async fn spec_lent_003_a_right_the_plugin_lacks_refuses_the_use() {
    use crate::product::lent_tools::{tests as lent, UseRefused};

    let (gateway, state, terminal) = lending_a_terminal(PluginRight::SessionsRead).await;
    let principal = app_principal(&gateway, &state).await;
    let phone = lent::phone(Some(OPEN_TERMINAL), &principal);
    let used = lent::uses(&state, phone, "notes/name-it", json!({ "title": "x" })).await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
        "{used:?}"
    );
    assert_eq!(terminal.told.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(
        calls_kept(&gateway.journal.settled(1).await),
        [(SessionEvent::Denied, "terminals.rename".to_owned())]
    );
}

#[derive(Default)]
struct TapsBy(Mutex<Vec<(String, Value)>>);

#[async_trait::async_trait]
impl Handle<nessa_contract_machines::methods::SimulatorsTap> for TapsBy {
    async fn handle(
        &self,
        caller: &Caller,
        params: nessa_contract_machines::shapes::SimulatorTapParams,
    ) -> Result<nessa_contract_machines::shapes::SimulatorSpot, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
    {
        let spot = params.spot.unwrap();
        let tapped = json!([params.simulator_id, spot.x, spot.y]);
        let by = caller.principal().as_str().to_owned();
        self.0.lock().unwrap().push((by, tapped));
        Ok(spot)
    }
}

async fn lending_the_simulator() -> (
    Gateway,
    ProductRouteState,
    Arc<super::route_fixture::Authority>,
    Arc<TapsBy>,
) {
    let gateway = with_an_app_that(PluginRight::SessionsRead).await;
    let (state, authority) = fixture(MembershipRole::Admin);
    let taps = Arc::new(TapsBy::default());
    let routes = Routes::new().on::<nessa_contract_machines::methods::SimulatorsTap, _>(&taps);
    let state = gateway.started_for(state).with_areas(routes);
    (gateway, state, authority, taps)
}

#[tokio::test]
async fn spec_lent_009_a_use_of_nessas_tool_is_the_persons_call_kept_as_the_agents_ask() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use nessa_session_view::view::CompanionLends;

    let (gateway, state, _authority, taps) = lending_the_simulator().await;
    let session = authenticate(&state).await;
    let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
    let middle = json!({ "x": 5000, "y": 2500 });
    let used = lent::uses(&state, phone(), "nessa/tap", middle.clone()).await;
    assert_eq!(used, Ok(middle.clone()));
    let tapped = ("principal".to_owned(), json!([lent::PHONE, 5000, 2500]));
    assert_eq!(*taps.0.lock().unwrap(), [tapped]);
    let records = gateway.journal.settled(1).await;
    let kept = &records[0];
    assert_eq!(kept.event, SessionEvent::Allowed);
    assert_eq!(kept.method.as_deref(), Some("simulators.tap"));
    assert_eq!(kept.target.as_deref(), Some(lent::PHONE));
    assert_eq!(kept.principal.as_ref().unwrap().as_str(), "principal");
    assert_eq!(kept.credential.as_ref().unwrap().as_str(), "credential");
    let asked = kept.asked_by.as_ref().unwrap();
    assert_eq!((asked.chat.as_str(), asked.tool.as_str()), (lent::CHAT, "nessa/tap"));

    let broken = &gateway.journal.broken;
    broken.store(true, std::sync::atomic::Ordering::SeqCst);
    let used = lent::uses(&state, phone(), "nessa/tap", middle).await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "audit_unavailable"),
        "{used:?}"
    );
    assert_eq!(taps.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn spec_lent_011_a_view_hears_the_numbers_of_a_use_once_it_is_recorded() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::Numbers;
    use crate::product::session_journal::MayGoOn;
    use nessa_session_view::view::{CompanionLends, CompanionUseNumber};

    let (gateway, state, _authority, _taps) = lending_the_simulator().await;
    let session = authenticate(&state).await;
    let (terminals, of_app, _) = lending_a_terminal(PluginRight::TerminalsChangeEverywhere).await;
    let principal = app_principal(&terminals, &of_app).await;
    let heard = Arc::new(Mutex::new(Vec::new()));
    let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
    let using = |state: &ProductRouteState, beside, name: &'static str, added, may: Result<(), &'static str>| {
        let (state, heard) = (state.clone(), heard.clone());
        async move {
            let may_go_on = move || -> MayGoOn { Box::pin(async move { may.map(|()| None) }) };
            let hears = move |numbers| heard.lock().unwrap().push(numbers);
            lent::uses_told(&state, beside, name, added, may_go_on, hears).await
        }
    };
    let middle = || json!({ "x": 5000, "y": 2500 });
    using(&state, phone(), "nessa/tap", middle(), Ok(())).await.unwrap();
    let place = lent::phone(Some(OPEN_TERMINAL), &principal);
    let secret = json!({ "title": "secret words" });
    using(&of_app, place, "notes/name-it", secret, Ok(())).await.unwrap();
    let number = |name: &str, value| CompanionUseNumber { name: name.to_owned(), value };
    let spot = || vec![number("x", 5000), number("y", 2500)];
    let told = [Numbers::Sent(spot()), Numbers::Answered(spot()), Numbers::Sent(vec![])];
    assert_eq!(*heard.lock().unwrap(), told);

    let gone = using(&state, phone(), "nessa/tap", middle(), Err("not_lent"));
    gone.await.unwrap_err();
    let broken = &gateway.journal.broken;
    broken.store(true, std::sync::atomic::Ordering::SeqCst);
    let unkept = using(&state, phone(), "nessa/tap", middle(), Ok(()));
    unkept.await.unwrap_err();
    assert_eq!(*heard.lock().unwrap(), told);
}

struct Sideways;

#[async_trait::async_trait]
impl Handle<nessa_contract_machines::methods::SimulatorsTap> for Sideways {
    async fn handle(
        &self,
        _: &Caller,
        _: nessa_contract_machines::shapes::SimulatorTapParams,
    ) -> Result<nessa_contract_machines::shapes::SimulatorSpot, Refused<nessa_contract_machines::methods::SimulatorsTapError>>
    {
        use nessa_contract_machines::{methods::SimulatorsTapError, shapes};
        let reason = "Turn it upright and try again.".to_owned();
        let details = shapes::SimulatorFailedDetails { reason };
        Err(Refused::Because(SimulatorsTapError::SimulatorFailed(details)))
    }
}

#[tokio::test]
async fn spec_lent_003_a_refusals_reason_goes_to_the_agent() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use nessa_session_view::view::CompanionLends;

    let gateway = with_an_app_that(PluginRight::SessionsRead).await;
    let (state, _authority) = fixture(MembershipRole::Admin);
    let routes = Routes::new()
        .on::<nessa_contract_machines::methods::SimulatorsTap, _>(&Arc::new(Sideways));
    let state = gateway.started_for(state).with_areas(routes);
    let session = authenticate(&state).await;
    let phone = lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
    let at = json!({ "x": 1, "y": 2 });
    let refused = UseRefused::Call {
        code: "simulator_failed".to_owned(),
        message: "Turn it upright and try again.".to_owned(),
    };
    assert_eq!(lent::uses(&state, phone, "nessa/tap", at).await, Err(refused));
}

#[tokio::test]
async fn spec_lent_009_a_use_of_nessas_tool_no_longer_lent_is_denied_to_the_agent() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use crate::product::session_journal::MayGoOn;
    use nessa_session_view::view::CompanionLends;

    let (gateway, state, _authority, taps) = lending_the_simulator().await;
    let session = authenticate(&state).await;
    let phone = lent::nessas_phone(Held::through(&session), CompanionLends::Everything);
    let spot = json!({ "x": 1, "y": 1 });
    let gone = || -> MayGoOn { Box::pin(async { Err("not_lent") }) };
    let used = lent::uses_while(&state, phone, "nessa/tap", spot, gone).await;
    assert_eq!(used, Err(UseRefused::NotLent));
    assert!(taps.0.lock().unwrap().is_empty());
    let records = gateway.journal.settled(2).await;
    assert_eq!(denials(&records), ["simulators.tap"]);
    let denied = |one: &&SessionRecord| one.event == SessionEvent::Denied;
    let kept = records.iter().find(denied).unwrap();
    assert_eq!(kept.asked_by.as_ref().unwrap().tool, "nessa/tap");
}

#[tokio::test]
async fn spec_lent_009_a_sign_in_that_cannot_be_read_now_is_not_kept_as_a_denial() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use nessa_session_view::view::CompanionLends;

    let (gateway, state, _authority, taps) = lending_the_simulator().await;
    let mut held = Held::through(&authenticate(&state).await);
    held.may_still = Err(AccessError::Unavailable);
    let phone = lent::nessas_phone(held, CompanionLends::Everything);
    let used = lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 })).await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "busy"),
        "{used:?}"
    );
    assert!(taps.0.lock().unwrap().is_empty());
    let records = gateway.journal.settled(1).await;
    assert!(denials(&records).is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_lent_009_signing_out_of_the_browser_ends_what_its_view_lends() {
    use super::super::subscriptions::provider_probe::signed_in_browser;
    use crate::product::lent_tools::{tests as lent, UseRefused};
    use nessa_session_view::view::CompanionLends;

    let (gateway, state, _authority, taps) = lending_the_simulator().await;
    let session = authenticate(&state).await;
    let (browser, present) = signed_in_browser(state.clone(), &session);
    let standing = || {
        let asks = crate::product::areas::standing_of(&browser);
        nessa_gateway_frame::Standing::new(session.clone(), asks)
    };
    let tap = || {
        let phone = lent::nessas_phone(standing(), CompanionLends::Everything);
        lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 }))
    };
    assert_eq!(tap().await, Ok(json!({ "x": 1, "y": 1 })));
    present.store(false, std::sync::atomic::Ordering::SeqCst);
    let used = tap().await;
    assert!(
        matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed"),
        "{used:?}"
    );
    assert_eq!(taps.0.lock().unwrap().len(), 1);
    let records = gateway.journal.settled(4).await;
    assert_eq!(denials(&records), ["simulators.tap"]);
}

#[tokio::test]
async fn spec_lent_009_a_sign_in_that_ended_or_lost_the_right_uses_nothing() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use nessa_auth::domain::MembershipStatus;
    use nessa_session_view::view::CompanionLends;

    let (gateway, state, authority, taps) = lending_the_simulator().await;
    let not_allowed = |used: Result<Value, UseRefused>| {
        let is_so = matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_allowed");
        assert!(is_so, "{used:?}");
    };
    let taps_in = |phone| lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 }));
    let session = authenticate(&state).await;
    let phone = || lent::nessas_phone(Held::through(&session), CompanionLends::Everything);

    let grants = &nessa_types::permissions::person_and(&[]);
    *authority.snapshot.lock().unwrap() =
        snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    not_allowed(taps_in(phone()).await);
    let records = gateway.journal.settled(1).await;
    let kept = &records[0];
    assert_eq!(kept.event, SessionEvent::Denied);
    assert_eq!(kept.target.as_deref(), Some(lent::PHONE));
    assert_eq!(kept.asked_by.as_ref().unwrap().tool, "nessa/tap");
    assert_eq!(denials(&records), ["simulators.tap"]);

    authority.now.store(201, std::sync::atomic::Ordering::SeqCst);
    let used = taps_in(phone()).await;
    let signed_out = matches!(&used, Err(UseRefused::Call { code, .. }) if code == "not_signed_in");
    assert!(signed_out, "{used:?}");
    let records = gateway.journal.settled(4).await;
    assert_eq!(denials(&records), ["simulators.tap", "simulators.tap"]);
    assert!(taps.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_lent_010_what_is_lent_follows_what_the_view_lends() {
    use crate::product::lent_tools::tests::{self as lent, Held};
    use crate::product::lent_tools::UseRefused;
    use nessa_session_view::view::CompanionLends;

    let (_gateway, state, _authority, taps) = lending_the_simulator().await;
    let session = authenticate(&state).await;
    let phone = |lends| lent::nessas_phone(Held::through(&session), lends);
    let names = |lends| lent::names(&state, phone(lends));
    let reads = ["nessa/look", "nessa/items"];
    let everything = names(CompanionLends::Everything).await;
    assert_eq!(everything.len(), 7);
    assert_eq!(everything[..2], reads);
    assert_eq!(names(CompanionLends::Reading).await, reads);
    assert!(names(CompanionLends::Nothing).await.is_empty());
    let phone = phone(CompanionLends::Reading);
    let used = lent::uses(&state, phone, "nessa/tap", json!({ "x": 1, "y": 1 })).await;
    assert_eq!(used, Err(UseRefused::NotLent));
    assert!(taps.0.lock().unwrap().is_empty());
}
