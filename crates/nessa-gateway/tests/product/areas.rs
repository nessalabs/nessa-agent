use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::product::app_session::right_of;
use crate::product::method_list::{action_for_method, ProductMethod};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::executions::{GrantInitiator, SharedInitiator};
use nessa_contract_people::methods::{
    GroupsDelete, GroupsDeleteError, GroupsList, GroupsListError,
};
use nessa_contract_people::shapes::{
    GroupChangeResult, GroupView, GroupsDeleteParams, GroupsListResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::limits::MAX_PAYLOAD_BYTES;
use nessa_product_values::{Applied, NoParams, ProductLane, SharedRefusal};
use nessa_telemetry::{Event, Failure, Runs, Shape, Sink, StartedBy, Telemetry};
use serde_json::{json, Value};
use tokio::sync::Semaphore;

use super::super::admission::Request;
use super::super::groups::{asked, call, code, registry, session_without_areas};
use super::*;
use nessa_auth::domain::MembershipRole;

#[derive(Clone, Copy)]
enum Does {
    Panics,
    Answers,
    IsOut,
    TellsWhyItIsOut,
    Refuses,
    IsTooLarge,
}

struct Area {
    does: Does,
    may_go_on: Arc<Semaphore>,
}

#[async_trait]
impl Handle<GroupsList> for Area {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GroupsListResult, Refused<GroupsListError>> {
        self.may_go_on.acquire().await.unwrap().forget();
        match self.does {
            Does::Panics => panic!("a handler that breaks"),
            Does::IsOut => Err(Refused::Shared(SharedRefusal::Unavailable)),
            Does::TellsWhyItIsOut => {
                Run::here().raise_failed(Failure::new("store", "read", "disk"), None);
                Err(Refused::Shared(SharedRefusal::Unavailable))
            }
            Does::Refuses => Err(Refused::Shared(SharedRefusal::RevisionMoved {
                revision: Some(9),
            })),
            Does::Answers => Ok(GroupsListResult {
                revision: 1,
                items: vec![],
            }),
            Does::IsTooLarge => Ok(GroupsListResult {
                revision: 1,
                items: vec![GroupView {
                    group_id: "group".to_owned(),
                    parent_id: None,
                    name: "a".repeat(MAX_PAYLOAD_BYTES as usize),
                    member_count: 0,
                }],
            }),
        }
    }
}

#[async_trait]
impl Handle<GroupsDelete> for Area {
    async fn handle(
        &self,
        _: &Caller,
        _: GroupsDeleteParams,
    ) -> Result<GroupChangeResult, Refused<GroupsDeleteError>> {
        Err(Refused::UnknownShared(SharedRefusal::Unavailable))
    }
}

#[derive(Clone, Default)]
struct Failures(Arc<Mutex<Vec<String>>>);

impl Sink for Failures {
    fn emit(&self, event: &Event) {
        if let Shape::Failed { failure, .. } = event.shape() {
            let told = format!("{} {}", failure.step(), failure.problem());
            self.0.lock().unwrap().push(told);
        }
    }
}

pub(crate) const EMPTY_OR_NOT: [(fn() -> Value, bool); 4] = [
    (|| Value::Null, true),
    (|| json!({}), true),
    (|| json!([]), false),
    (|| json!({ "group": "design" }), false),
];

const DEADLINE: Duration = Duration::from_secs(2);

struct World {
    state: ProductRouteState,
    session: AuthenticatedSession,
    may_go_on: Arc<Semaphore>,
    telemetry: Telemetry,
    failures: Failures,
}

async fn world(does: Does) -> World {
    let directory = tempfile::tempdir().unwrap();
    let (state, session) = session_without_areas(MembershipRole::Admin, registry(&directory)).await;
    let may_go_on = Arc::new(Semaphore::new(1));
    let area = Arc::new(Area {
        does,
        may_go_on: may_go_on.clone(),
    });
    let failures = Failures::default();
    let telemetry = Telemetry::new(vec![Box::new(failures.clone())], 8).unwrap();
    World {
        state: state.with_runs(Runs::new(telemetry.clone())).with_areas(
            Routes::new()
                .on_within::<GroupsList, _>(&area, DEADLINE)
                .on::<GroupsDelete, _>(&area),
        ),
        session,
        may_go_on,
        telemetry,
        failures,
    }
}

impl World {
    async fn list(&self) -> Result<Value, (String, Option<Value>)> {
        call(&self.state, &self.session, "groups.list", json!({})).await
    }

    fn told(&self) -> Vec<String> {
        assert!(self.telemetry.flush(Duration::from_secs(10)));
        self.failures.0.lock().unwrap().clone()
    }
}

#[test]
fn spec_gwcall_013_every_method() {
    let areas = none_set_up();
    for method in ProductMethod::ALL {
        let name = method.as_str();
        let by_an_area = matches!(method, answered_by_an_area!());
        assert_eq!(areas.routes().answers(name), by_an_area, "{name}");
        assert!(!by_an_area || method.lane() != ProductLane::RecordReads);
    }
}

#[tokio::test]
async fn spec_gwcall_003_not_set_up_at_the_gateway() {
    let directory = tempfile::tempdir().unwrap();
    for (role, refused) in [
        (MembershipRole::Admin, "not_supported"),
        (MembershipRole::Member, "not_allowed"),
    ] {
        let (state, session) = session_without_areas(role, registry(&directory)).await;
        let answer = call(&state, &session, "groups.list", json!({})).await;
        assert_eq!(code(answer), refused);
        drop(std::fs::remove_dir_all(directory.path().join("auth")));
    }
}

#[tokio::test]
async fn spec_machfolder_006_only_the_owner() {
    let methods = [
        ("machineFolders.listPlaces", json!({})),
        ("machineFolders.list", json!({"path": "/"})),
        ("machineFolders.search", json!({"path": "/", "words": "a"})),
        (
            "machineFolders.create",
            json!({"requestId": "r", "path": "/", "name": "a"}),
        ),
    ];
    let directory = tempfile::tempdir().unwrap();
    for (role, refused) in [
        (MembershipRole::Admin, "not_supported"),
        (MembershipRole::Member, "not_allowed"),
    ] {
        let (state, session) = session_without_areas(role, registry(&directory)).await;
        for (method, params) in &methods {
            let answer = call(&state, &session, method, params.clone()).await;
            assert_eq!(code(answer), refused, "{method}");
        }
        drop(std::fs::remove_dir_all(directory.path().join("auth")));
    }
    for (method, _) in &methods {
        let grant = action_for_method(method).unwrap();
        assert_eq!(right_of(method), None, "{method}: an app");
        assert!(
            !nessa_types::permissions::OWNER_PHONE.contains(&grant),
            "{method}: a phone"
        );
    }
}

#[tokio::test]
async fn spec_gwcall_003_absent_params_mean_none_by_the_way_in() {
    let world = world(Does::Refuses).await;
    world.may_go_on.add_permits(1);
    let asked = |params| async {
        code(call(&world.state, &world.session, "groups.list", params).await) != "invalid_request"
    };
    for (params, taken) in EMPTY_OR_NOT {
        assert_eq!(asked(params()).await, taken, "{}", params());
    }
}

#[tokio::test]
async fn spec_gwcall_006_a_handler_that_breaks_at_the_gateway() {
    let world = world(Does::Panics).await;
    assert_eq!(code(world.list().await), "internal_error");
    assert_eq!(world.told(), ["groups.list broke"]);
}

#[tokio::test]
async fn spec_devrun_001_an_area_tells_an_outage_once_and_a_refusal_never() {
    let out = world(Does::IsOut).await;
    assert_eq!(code(out.list().await), "unavailable");
    assert_eq!(out.told(), ["groups.list unavailable"]);
    let explained = world(Does::TellsWhyItIsOut).await;
    assert_eq!(code(explained.list().await), "unavailable");
    assert_eq!(explained.told(), ["read disk"]);
    let refuses = world(Does::Refuses).await;
    assert_eq!(code(refuses.list().await), "revision_moved");
    assert!(refuses.told().is_empty());
}

#[tokio::test]
async fn spec_gwcall_003_a_role_taken_away_after_signing_in() {
    let signed_in_as_admin = world(Does::Answers).await.session;
    let directory = tempfile::tempdir().unwrap();
    let today = session_without_areas(MembershipRole::Member, registry(&directory)).await;
    let area = Arc::new(Area {
        does: Does::Answers,
        may_go_on: Arc::new(Semaphore::new(1)),
    });
    let state = today.0.with_areas(Routes::new().on::<GroupsList, _>(&area));
    let answer = call(&state, &signed_in_as_admin, "groups.list", json!({})).await;
    assert_eq!(code(answer), "not_allowed");
}

#[tokio::test]
async fn spec_gwcall_002_the_wire_says_whether_it_happened() {
    let world = world(Does::Refuses).await;
    let delete = json!({ "ifRevision": 1, "groupId": "design" });
    for (method, params, said) in [
        ("groups.list", json!({}), Applied::No),
        ("groups.delete", json!({ "groupId": 7 }), Applied::No),
        ("groups.delete", delete, Applied::Unknown),
    ] {
        let refused = asked(&world.state, &world.session, method, params).await;
        assert_eq!(refused.error.unwrap().applied, said, "{method}");
    }
}

#[tokio::test]
async fn spec_gwcall_012_too_large_for_the_socket() {
    let (lines, _writing) = Lines::written_here();
    let world = world(Does::IsTooLarge).await;
    assert_eq!(code(world.list().await), "too_large");
    let text = lines.text();
    assert!(text.contains("product.max_payload_bytes"), "{text}");
}

#[tokio::test]
async fn spec_gwcall_009_the_sockets_place_stays_with_the_work() {
    let world = world(Does::Refuses).await;
    world.may_go_on.forget_permits(1);
    let requests = world.state.admission.requests().clone();
    let free = requests.available_permits();
    let frame = RequestFrame {
        kind: "req".to_owned(),
        id: "list".to_owned(),
        method: "groups.list".to_owned(),
        params: json!({}),
    };
    let Ok(admitted) = world.state.admission.admit(Request::decode(frame)) else {
        panic!("a free lane admits")
    };
    let run = world
        .state
        .runs
        .begin(None, StartedBy::Request("groups.list"));
    let answering = answer(
        &world.state,
        world.state.connection_work.connected(
            &world.session,
            None,
            None,
            standing_of(&world.state),
        ),
        admitted,
        None,
        run,
    );
    assert!(
        nessa_timer::clock::timeout(Duration::from_millis(200), answering)
            .await
            .is_err()
    );
    assert_eq!(requests.available_permits(), free - 1);
    world.may_go_on.add_permits(1);
    let back =
        nessa_timer::clock::timeout(Duration::from_secs(5), requests.acquire_many(free as u32));
    assert!(back.await.is_ok(), "the work ended and kept its place");
}

#[tokio::test]
async fn spec_gwcall_003_a_malformed_frame_reaches_no_handler() {
    let world = world(Does::Panics).await;
    let frame = RequestFrame {
        kind: "req".to_owned(),
        id: String::new(),
        method: "groups.list".to_owned(),
        params: json!({}),
    };
    let answer = super::super::socket::dispatch(&world.state, &world.session, frame).await;
    assert!(super::super::socket::refused_with(
        &answer,
        "invalid_request"
    ));
    assert_eq!(world.may_go_on.available_permits(), 1);
}

#[test]
fn spec_gwcall_005_what_a_caller_was_admitted_as() {
    let grant = GrantInitiator::new("phone", 4).unwrap();
    let shared = SharedInitiator::new("ada").unwrap();
    for (initiation, expected) in [
        (Initiation::owner(), AdmittedAs::Owner),
        (
            Initiation::grant(grant),
            AdmittedAs::Grant {
                receiver: "phone".to_owned(),
                policy_revision: 4,
            },
        ),
        (
            Initiation::shared(shared),
            AdmittedAs::Share {
                person: "ada".to_owned(),
            },
        ),
    ] {
        assert_eq!(admitted_as(&initiation), Some(expected));
    }
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn written_here() -> (Self, impl Sized) {
        let lines = Self::default();
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(move || writer.clone())
            .finish();
        let so_no_other_test_decides_for_this_one = tracing::Dispatch::new(
            tracing_subscriber::fmt()
                .with_writer(std::io::sink)
                .finish(),
        );
        let here = tracing::subscriber::set_default(subscriber);
        (lines, (here, so_no_other_test_decides_for_this_one))
    }

    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    fn one(&self, said: &str) -> String {
        let text = self.text();
        let ends: Vec<_> = text.lines().filter(|line| line.contains(said)).collect();
        assert_eq!(ends.len(), 1, "{said}: {text}");
        ends[0].to_owned()
    }
}

fn says(line: &str, parts: &[&str]) {
    for part in parts {
        assert!(line.contains(part), "{part}: {line}");
    }
}

const ENDED: &str = "a request ended";

#[tokio::test]
async fn spec_gwcall_011_the_gateway_writes_one_line_for_each_end() {
    let (lines, _writing) = Lines::written_here();
    for (does, level, how, happened) in [
        (Does::Answers, "DEBUG", "how=Answered", "happened=None"),
        (
            Does::Refuses,
            "INFO",
            "how=Refused(\"revision_moved\")",
            "happened=Some(No)",
        ),
        (Does::Panics, "INFO", "how=Broke", "happened=Some(No)"),
    ] {
        lines.0.lock().unwrap().clear();
        let _ = world(does).await.list().await;
        let line = lines.one(ENDED);
        let who = "principal=\"principal\"";
        says(
            &line,
            &[
                level,
                "method=\"groups.list\"",
                who,
                how,
                happened,
                "took_ms=",
                "run=",
            ],
        );
        assert_eq!(line.matches("run{").count(), 1, "{line}");
    }
    lines.0.lock().unwrap().clear();
    let world = world(Does::Answers).await;
    let gone = json!({ "ifRevision": 1, "groupId": "design" });
    let unknown = call(&world.state, &world.session, "groups.delete", gone).await;
    assert_eq!(code(unknown), "unavailable");
    says(
        &lines.one(ENDED),
        &["method=\"groups.delete\"", "happened=Some(Unknown)"],
    );
}

#[tokio::test]
async fn spec_gwcall_011_work_past_its_deadline_writes_a_late_line() {
    let (lines, _writing) = Lines::written_here();
    let world = world(Does::Answers).await;
    world.may_go_on.forget_permits(1);
    assert_eq!(code(world.list().await), "internal_error");
    says(&lines.one(ENDED), &["how=DeadlinePassed"]);
    assert_eq!(world.told(), ["groups.list deadline_passed"]);
    world.may_go_on.add_permits(1);
    let late = "work ended after its answer";
    for _ in 0..500 {
        if lines.text().contains(late) {
            break;
        }
        nessa_timer::clock::sleep(Duration::from_millis(10)).await;
    }
    says(
        &lines.one(late),
        &["how=Answered", "method=\"groups.list\""],
    );
}
