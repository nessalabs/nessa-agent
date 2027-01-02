use std::sync::{Arc, Mutex};

use super::budgets::{call, holding, ledger, spend, NOW};
use super::groups::{code, registry, session};
use super::state::ProductRouteState;
use async_trait::async_trait;
use nessa_agent_launch::protocol::PayerKind;
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth::application::group_admin::GroupAdmin;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{MembershipRole, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_auth_adapters::local::GroupStore;
use nessa_conversation::application::{
    ConversationCreations, ConversationError, ConversationFuture, CreationCount,
};
use nessa_gateway_machines::{UsageSummaryArea, WorkedOn};
use nessa_issues::application::{IssueStore, NewIssue, Opening};
use nessa_issues::domain::{
    Actor, Description, Entry, EntryId, EntryKind, Issue, IssueEvent, IssueId, IssueNumber, Labels,
    PersonMove, Priority, ProjectId, Status, Tally, ThreadId, Title,
};
use nessa_issues::infrastructure::LocalIssueStore;
use nessa_model_egress::application::{
    DayRecorded, EgressStoreError, PayerDays, ProviderDays, UsageGrouping, UsageQuery, UsageTotals,
    UsageWindow,
};
use nessa_model_egress::domain::{CostMicros, UtcDay};
use nessa_model_egress::infrastructure::Ledger;
use serde_json::{json, Value};

const ORGANIZATION: &str = "organization";
const DAY: &str = "2025-12-06";
const NEXT_DAY: &str = "2025-12-07";

struct Creations(Vec<CreationCount>);

impl ConversationCreations for Creations {
    fn creations(
        &self,
        _: &OrganizationId,
        from_ms: u64,
        to_ms: u64,
    ) -> ConversationFuture<'_, Vec<CreationCount>> {
        let inside = (from_ms..to_ms).contains(&NOW);
        let found = if inside { self.0.clone() } else { Vec::new() };
        Box::pin(async move { Ok(found) })
    }
}

struct NoCreations;

impl ConversationCreations for NoCreations {
    fn creations(
        &self,
        _: &OrganizationId,
        _: u64,
        _: u64,
    ) -> ConversationFuture<'_, Vec<CreationCount>> {
        Box::pin(async { Err(ConversationError::InvalidInput) })
    }
}

struct NoLedger;

#[async_trait]
impl UsageQuery for NoLedger {
    async fn summary(
        &self,
        _: &UsageWindow,
        _: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        Err(EgressStoreError::Unavailable("down".into()))
    }
}

struct Reconciling {
    ledger: Ledger,
    payers: Arc<Mutex<Vec<PayerDays>>>,
}

#[async_trait]
impl UsageQuery for Reconciling {
    async fn summary(
        &self,
        window: &UsageWindow,
        by: &UsageGrouping,
    ) -> Result<UsageTotals, EgressStoreError> {
        let window = UsageWindow {
            payers: self.payers.lock().unwrap().clone(),
            ..window.clone()
        };
        self.ledger.summary(&window, by).await
    }
}

fn organization() -> OrganizationId {
    OrganizationId::new(ORGANIZATION).unwrap()
}

fn person(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

fn team(id: &str) -> Owner {
    Owner::new(organization(), OwnerRef::parse("group", id).unwrap())
}

fn own(name: &str) -> Owner {
    Owner::person(organization(), person(name))
}

fn made(owner: &Owner, creator: &str, count: u32) -> CreationCount {
    CreationCount {
        owner: owner.clone(),
        creator: person(creator),
        count,
    }
}

async fn opened(store: &LocalIssueStore, owner: &Owner, by: Actor) -> IssueId {
    let id = IssueId::mint();
    let at = i64::try_from(NOW).unwrap();
    let issue = Issue {
        id: id.clone(),
        number: IssueNumber::new(1).unwrap(),
        project: ProjectId::new("default").unwrap(),
        title: Title::new("Count me").unwrap(),
        description: Description::new("Make it so").unwrap(),
        status: Status::Todo,
        priority: Priority::High,
        labels: Labels::new(Vec::new()).unwrap(),
        parent: None,
        external: Vec::new(),
        mirror_of: None,
        created_by: by.clone(),
        created_at: at,
        updated_at: at,
        version: 0,
        lead: None,
        helpers: Vec::new(),
        change_seq: 0,
        description_source_bytes: None,
        tally: Tally::default(),
    };
    let opened = IssueEvent::Opened(Box::new(issue.opened()));
    store
        .create(
            owner.clone(),
            NewIssue {
                issue,
                opened: Entry {
                    id: EntryId::mint(),
                    issue: id.clone(),
                    at,
                    author: by,
                    kind: EntryKind::Event(opened),
                },
                only_if: Opening::InNessaProject,
                asked: None,
            },
        )
        .await
        .unwrap()
        .unwrap();
    id
}

async fn closed(store: &LocalIssueStore, owner: &Owner, id: &IssueId, by: Actor) {
    let at = i64::try_from(NOW).unwrap() + 1;
    let issue = store
        .read(owner.clone(), id.clone())
        .await
        .unwrap()
        .unwrap();
    let change = issue
        .person_move(issue.version, PersonMove::Close, at)
        .unwrap();
    let entry = Entry {
        id: EntryId::mint(),
        issue: id.clone(),
        at,
        author: by,
        kind: EntryKind::Event(IssueEvent::StatusChanged {
            from: issue.status,
            to: Status::Done,
        }),
    };
    store
        .commit(owner.clone(), issue.version, change, vec![entry])
        .await
        .unwrap()
        .unwrap();
}

struct Fixture {
    bare: ProductRouteState,
    groups: Arc<dyn GroupAdmin>,
    state: ProductRouteState,
    session: AuthenticatedSession,
    ledger: Ledger,
    payers: Arc<Mutex<Vec<PayerDays>>>,
    issues: Arc<LocalIssueStore>,
    _directory: tempfile::TempDir,
}

pub(crate) fn summing(
    state: ProductRouteState,
    groups: Option<Arc<dyn GroupAdmin>>,
    worked_on: Option<WorkedOn>,
) -> ProductRouteState {
    state.with_areas(UsageSummaryArea { worked_on, groups }.routes())
}

async fn fixture(role: MembershipRole, creations: Vec<CreationCount>) -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let file = registry(&directory);
    let groups: Arc<dyn GroupAdmin> = Arc::new(GroupStore::new(Arc::clone(&file)));
    let (state, session) = session(role, file).await;
    let ledger = ledger(&directory);
    holding(&ledger).await;
    let payers = Arc::new(Mutex::new(Vec::new()));
    let private = directory.path().join("issues");
    nessa_local_storage::create_directory(&private).unwrap();
    let issues = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
    let bare = state.clone();
    let worked_on = WorkedOn {
        usage: Arc::new(Reconciling {
            ledger: ledger.clone(),
            payers: payers.clone(),
        }),
        issues: issues.clone(),
        conversations: Arc::new(Creations(creations)),
    };
    let state = summing(state, Some(groups.clone()), Some(worked_on));
    Fixture {
        bare,
        groups,
        state,
        session,
        ledger,
        payers,
        issues,
        _directory: directory,
    }
}

async fn summary(fixture: &Fixture, params: Value) -> Result<Value, (String, Option<Value>)> {
    call(&fixture.state, &fixture.session, "usage.getSummary", params).await
}

fn row(subject: Value, counts: [u64; 7]) -> Value {
    let [cost, requests, turns, active, chats, created, closed] = counts;
    json!({
        "subject": subject, "costMicros": cost, "requests": requests, "turns": turns,
        "sessionsActive": active, "sessionsCreated": chats, "issuesCreated": created,
        "issuesClosed": closed,
    })
}

#[tokio::test]
async fn spec_usesum_001_rows_join_spend_and_work_by_subject() {
    let red = team("grp_red");
    let fixture = fixture(
        MembershipRole::Admin,
        vec![
            made(&red, "alice", 2),
            made(&team("grp_blue"), "bob", 1),
            made(&own("carol"), "carol", 4),
        ],
    )
    .await;
    spend(&fixture.ledger, 1, "grp_red", "alice", 5).await;
    spend(&fixture.ledger, 2, "grp_red", "alice", 7).await;
    spend(&fixture.ledger, 3, "grp_red", "bob", 3).await;
    spend(&fixture.ledger, 4, "grp_blue", "alice", 11).await;
    let alice = Actor::Person(person("alice"));
    let agent = Actor::Thread(ThreadId::new("t1").unwrap());
    let first = opened(&fixture.issues, &red, alice.clone()).await;
    closed(&fixture.issues, &red, &first, agent.clone()).await;
    let second = opened(&fixture.issues, &red, agent).await;
    closed(&fixture.issues, &red, &second, alice.clone()).await;
    opened(&fixture.issues, &own("dave"), Actor::Person(person("dave"))).await;

    let window = |by: &str| json!({"from": DAY, "to": NEXT_DAY, "by": by});
    let whole = row(json!({"kind": "organization"}), [26, 4, 4, 1, 7, 3, 2]);
    let organization = summary(&fixture, window("organization")).await.unwrap();
    assert_eq!(organization["rows"], json!([whole]));
    assert_eq!(organization["total"], whole);
    assert_eq!(organization["from"], DAY);
    assert_eq!(organization["to"], NEXT_DAY);
    assert_eq!(organization["asOfMs"], NOW);
    assert_eq!(organization["reconciledThrough"], Value::Null);
    assert_eq!(organization["unattributedMicros"], 0);
    assert!(organization.get("next").is_none());

    let teams = summary(&fixture, window("team")).await.unwrap();
    assert_eq!(
        teams["rows"],
        json!([
            row(
                json!({"kind": "team", "id": "grp_blue"}),
                [11, 1, 1, 1, 1, 0, 0]
            ),
            row(
                json!({"kind": "team", "id": "grp_red"}),
                [15, 3, 3, 1, 2, 2, 2]
            ),
        ])
    );
    assert_eq!(teams["total"], whole);

    let people = summary(&fixture, window("person")).await.unwrap();
    assert_eq!(
        people["rows"],
        json!([
            row(
                json!({"kind": "person", "id": "alice"}),
                [23, 3, 3, 1, 2, 1, 1]
            ),
            row(
                json!({"kind": "person", "id": "bob"}),
                [3, 1, 1, 1, 1, 0, 0]
            ),
            row(
                json!({"kind": "person", "id": "carol"}),
                [0, 0, 0, 0, 4, 0, 0]
            ),
            row(
                json!({"kind": "person", "id": "dave"}),
                [0, 0, 0, 0, 0, 1, 0]
            ),
        ])
    );
    assert_eq!(people["total"], whole);

    let listed = call(&fixture.state, &fixture.session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    let within = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "person", "teamId": root}),
    )
    .await;
    assert_eq!(code(within), "budget_subject_not_found");

    let later = summary(
        &fixture,
        json!({"from": NEXT_DAY, "to": "2025-12-08", "by": "person"}),
    )
    .await
    .unwrap();
    assert_eq!(later["rows"], json!([]));
    assert_eq!(later["total"], row(json!({"kind": "organization"}), [0; 7]));
    assert_eq!(later["asOfMs"], NOW);

    let paged = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "person", "after": "bob"}),
    )
    .await
    .unwrap();
    assert_eq!(paged["rows"].as_array().unwrap().len(), 2);
    assert_eq!(paged["rows"][0]["subject"]["id"], "carol");
}

#[tokio::test]
async fn spec_usesum_001_a_persons_cost_within_a_team_adds_up_to_the_teams() {
    let fixture = fixture(MembershipRole::Admin, Vec::new()).await;
    let listed = call(&fixture.state, &fixture.session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    let revision = listed["revision"].as_u64().unwrap();
    let made = call(
        &fixture.state,
        &fixture.session,
        "groups.create",
        json!({"ifRevision": revision, "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let design = made["groupId"].as_str().unwrap().to_owned();
    spend(&fixture.ledger, 1, &design, "alice", 5).await;
    spend(&fixture.ledger, 2, &design, "bob", 7).await;
    spend(&fixture.ledger, 3, &root, "alice", 100).await;
    let within = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "person", "teamId": design}),
    )
    .await
    .unwrap();
    let paid: u64 = within["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["costMicros"].as_u64().unwrap())
        .sum();
    assert_eq!(paid, 12);
    assert_eq!(within["total"]["costMicros"], 12);
    assert_eq!(
        within["total"]["subject"],
        json!({"kind": "team", "id": design})
    );
    let teams = summary(&fixture, json!({"from": DAY, "to": NEXT_DAY, "by": "team"}))
        .await
        .unwrap();
    let design_row = teams["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["subject"]["id"] == design.as_str())
        .unwrap();
    assert_eq!(design_row["costMicros"], 12);
    assert_eq!(teams["rows"], json!([design_row]));
    assert_eq!(teams["total"]["costMicros"], 112);
}

#[tokio::test]
async fn spec_usesum_005_unattributed_cost_and_the_day_reconciled_through() {
    let fixture = fixture(MembershipRole::Admin, Vec::new()).await;
    let listed = call(&fixture.state, &fixture.session, "groups.list", json!({}))
        .await
        .unwrap();
    let root = listed["items"][0]["groupId"].as_str().unwrap().to_owned();
    let made = call(
        &fixture.state,
        &fixture.session,
        "groups.create",
        json!({"ifRevision": listed["revision"], "parentId": root, "name": "Design"}),
    )
    .await
    .unwrap();
    let design = made["groupId"].as_str().unwrap().to_owned();
    spend(&fixture.ledger, 1, &design, "alice", 5).await;
    let days = PayerDays {
        organization: ORGANIZATION.into(),
        payer_kind: PayerKind::Team,
        payer_group: "grp_payer".into(),
        provider: EgressProvider::Anthropic,
    };
    let day = UtcDay::parse(DAY).unwrap();
    fixture.ledger.set_store_clock(Some(day.end_ms()));
    let recorded = fixture
        .ledger
        .record(&days, day, CostMicros::new(40).unwrap())
        .await
        .unwrap();
    assert!(matches!(recorded, DayRecorded::Written(_)));
    let unnamed = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "organization"}),
    )
    .await
    .unwrap();
    assert_eq!(unnamed["unattributedMicros"], 40);
    assert_eq!(unnamed["reconciledThrough"], Value::Null);
    fixture.payers.lock().unwrap().push(days.clone());
    let window = |from: &str, to: &str, by: &str| json!({"from": from, "to": to, "by": by});
    for by in ["organization", "team", "person"] {
        let inside = summary(&fixture, window(DAY, NEXT_DAY, by)).await.unwrap();
        assert_eq!(inside["unattributedMicros"], 40, "{by}");
        assert_eq!(inside["reconciledThrough"], DAY, "{by}");
        assert_eq!(inside["total"]["costMicros"], 5, "{by}");
    }
    let later = summary(&fixture, window(NEXT_DAY, "2025-12-08", "organization"))
        .await
        .unwrap();
    assert_eq!(later["unattributedMicros"], 0);
    assert_eq!(later["reconciledThrough"], DAY);
    let within = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "person", "teamId": design}),
    )
    .await
    .unwrap();
    assert!(within.get("unattributedMicros").is_none());
    assert_eq!(within["reconciledThrough"], DAY);
    fixture.payers.lock().unwrap().push(PayerDays {
        provider: EgressProvider::Openai,
        ..days
    });
    let behind = summary(
        &fixture,
        json!({"from": DAY, "to": NEXT_DAY, "by": "organization"}),
    )
    .await
    .unwrap();
    assert_eq!(behind["reconciledThrough"], Value::Null);
}

#[tokio::test]
async fn spec_usesum_002_a_window_is_whole_utc_days_at_most_366() {
    let fixture = fixture(MembershipRole::Admin, Vec::new()).await;
    for (params, refused) in [
        (
            json!({"from": DAY, "to": DAY, "by": "team"}),
            "invalid_request",
        ),
        (
            json!({"from": NEXT_DAY, "to": DAY, "by": "team"}),
            "invalid_request",
        ),
        (
            json!({"from": "2025-02-30", "to": NEXT_DAY, "by": "team"}),
            "invalid_request",
        ),
        (
            json!({"from": "2025-12-6", "to": NEXT_DAY, "by": "team"}),
            "invalid_request",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "galaxy"}),
            "invalid_request",
        ),
        (json!({"from": DAY, "to": NEXT_DAY}), "invalid_request"),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "team", "teamId": "grp_red"}),
            "invalid_request",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "organization", "teamId": "grp_red"}),
            "invalid_request",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "team", "after": ""}),
            "invalid_request",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "team", "after": "c".repeat(513)}),
            "invalid_request",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "team", "more": 1}),
            "invalid_request",
        ),
        (
            json!({"from": "2025-01-01", "to": "2026-01-03", "by": "team"}),
            "usage_window_too_long",
        ),
        (
            json!({"from": DAY, "to": NEXT_DAY, "by": "person", "teamId": "grp_nobody"}),
            "budget_subject_not_found",
        ),
    ] {
        assert_eq!(
            code(summary(&fixture, params.clone()).await),
            refused,
            "{params}"
        );
    }
    let longest = summary(
        &fixture,
        json!({"from": "2025-01-01", "to": "2026-01-02", "by": "team"}),
    )
    .await
    .unwrap();
    assert_eq!(longest["to"], "2026-01-02");
}

#[tokio::test]
async fn spec_usesum_003_member_refused() {
    let fixture = fixture(MembershipRole::Member, Vec::new()).await;
    assert_eq!(
        code(summary(&fixture, json!({"from": DAY, "to": NEXT_DAY, "by": "team"})).await),
        "not_allowed"
    );
}

#[tokio::test]
async fn without_its_stores_the_summary_answers_unavailable() {
    let directory = tempfile::tempdir().unwrap();
    let file = registry(&directory);
    let groups = Arc::new(GroupStore::new(Arc::clone(&file)));
    let (state, session) = session(MembershipRole::Admin, file).await;
    let state = summing(state, Some(groups), None);
    assert_eq!(
        code(
            call(
                &state,
                &session,
                "usage.getSummary",
                json!({"from": DAY, "to": NEXT_DAY, "by": "team"})
            )
            .await
        ),
        "unavailable"
    );
}

#[tokio::test]
async fn a_source_that_cannot_be_read_answers_unavailable() {
    let window = json!({"from": DAY, "to": NEXT_DAY, "by": "person"});
    let fixture = fixture(MembershipRole::Admin, Vec::new()).await;
    for routes in [
        WorkedOn {
            usage: Arc::new(NoLedger),
            issues: fixture.issues.clone(),
            conversations: Arc::new(Creations(Vec::new())),
        },
        WorkedOn {
            usage: Arc::new(fixture.ledger.clone()),
            issues: fixture.issues.clone(),
            conversations: Arc::new(NoCreations),
        },
    ] {
        let state = summing(
            fixture.bare.clone(),
            Some(fixture.groups.clone()),
            Some(routes),
        );
        assert_eq!(
            code(call(&state, &fixture.session, "usage.getSummary", window.clone()).await),
            "unavailable"
        );
    }
}

#[tokio::test]
async fn usage_summary_pages_within_one_frame_and_keeps_whole_total() {
    use std::collections::BTreeSet;

    use nessa_auth::domain::MAX_IDENTIFIER_BYTES;
    use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};

    let organization = OrganizationId::new(ORGANIZATION).unwrap();
    let mut creations = Vec::new();
    let mut expected = BTreeSet::new();
    for index in 0..200_u32 {
        let person = format!("{index:03}{}", "\\".repeat(MAX_IDENTIFIER_BYTES - 3));
        assert_eq!(person.len(), MAX_IDENTIFIER_BYTES);
        let creator = PrincipalId::new(person.clone()).unwrap();
        creations.push(CreationCount {
            owner: Owner::person(organization.clone(), creator.clone()),
            creator,
            count: 1,
        });
        expected.insert(person);
    }
    let fixture = fixture(MembershipRole::Admin, creations).await;
    let request_id = "\\".repeat(256);
    let mut seen = BTreeSet::new();
    let mut after: Option<String> = None;
    let mut pages = 0_usize;
    loop {
        let params = match &after {
            Some(cursor) => json!({ "from": DAY, "to": NEXT_DAY, "by": "person", "after": cursor }),
            None => json!({ "from": DAY, "to": NEXT_DAY, "by": "person" }),
        };
        let page = summary(&fixture, params).await.unwrap();
        pages += 1;
        assert_eq!(page["total"]["sessionsCreated"], 200);
        let wire = OutgoingMessage::Response(ResponseFrame::success(&request_id, &page).unwrap())
            .to_wire_text()
            .unwrap();
        assert!(
            wire.len() <= MAX_PAYLOAD_BYTES as usize,
            "page {pages} exceeded frame limit: {} > {MAX_PAYLOAD_BYTES}",
            wire.len()
        );
        let rows = page["rows"].as_array().unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            let id = row["subject"]["id"].as_str().unwrap().to_owned();
            assert!(seen.insert(id), "duplicate usage row returned");
        }
        match page.get("next").and_then(|value| value.as_str()) {
            Some(next) => after = Some(next.to_owned()),
            None => break,
        }
    }
    assert!(pages > 1, "expected multiple pages, got {pages}");
    assert_eq!(seen, expected);
}
