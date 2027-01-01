use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    ProjectsMarkSteersEvaluated, ScorecardGetOverview, ScorecardListMoreRuns,
    ScorecardListMoreSteers, ScorecardListMoreTools, ScorecardListRules, ScorecardListRuns,
    ScorecardListSteers, ScorecardListTools, ScorecardSendSteers,
};
use nessa_conversation::application::{
    ConversationCaller, ScorecardChanges, ScorecardLongestWait, ScorecardMore, ScorecardOverview,
    ScorecardPart, ScorecardRule, ScorecardRuleState, ScorecardRuleUse, ScorecardRulesSummary,
    ScorecardSpot, ScorecardStanding, ScorecardSteer, ScorecardSteerAsk, ScorecardSteerOrigin,
    ScorecardSteerPlace, ScorecardSteerSend, ScorecardTestsStand, ScorecardTestsState,
    ScorecardTimeSpent, ScorecardToolAsk, ScorecardToolFailure, ScorecardToolGroup,
    ScorecardToolGroupKind, ScorecardToolNotRunBy, ScorecardToolRun, ScorecardToolRunEnd,
    ScorecardToolSection, ScorecardToolSectionId, SteerOriginKind,
};
use nessa_conversation_core::scorecard::SteerKind;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_scorecard::{Failed, OpensScorecard, ScorecardArea, ScorecardBackend};
use nessa_product_values::shapes::SessionErrorCode as Code;
use nessa_product_values::{Applied, ErrorCode, Method};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const STARTED_CHAT: &str = "7ca8c921-aebf-42e2-91c5-11d15fe541d9";

#[derive(Default)]
struct Door(Option<&'static str>);

#[async_trait]
impl OpensScorecard for Door {
    async fn open_read(
        &self,
        _: &'static str,
        caller: &Caller,
        _: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        let by = ConversationCaller::signed_in(caller.session(), request_id);
        self.0.map_or(Ok(by), Err)
    }

    async fn open_write(
        &self,
        _: &'static str,
        caller: &Caller,
        _: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        let by = ConversationCaller::signed_in(caller.session(), request_id);
        self.0.map_or(Ok(by), Err)
    }

    async fn open_project_write(
        &self,
        _: &'static str,
        caller: &Caller,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        let by = ConversationCaller::signed_in(caller.session(), request_id);
        self.0.map_or(Ok(by), Err)
    }
}

struct FakeBackend {
    fail: Option<Failed>,
    last_steer_ask: Mutex<Option<ScorecardSteerAsk>>,
    last_send: Mutex<Option<ScorecardSteerSend>>,
}

impl FakeBackend {
    fn ok() -> Self {
        Self {
            fail: None,
            last_steer_ask: Mutex::new(None),
            last_send: Mutex::new(None),
        }
    }

    fn err(code: Code, applied: Applied) -> Self {
        Self {
            fail: Some(Failed { code, applied }),
            last_steer_ask: Mutex::new(None),
            last_send: Mutex::new(None),
        }
    }

    fn check(&self) -> Result<(), Failed> {
        match self.fail {
            Some(f) => Err(f),
            None => Ok(()),
        }
    }
}

#[async_trait]
impl ScorecardBackend for FakeBackend {
    async fn overview(
        &self,
        _: ConversationCaller,
        _: ConversationId,
    ) -> Result<ScorecardOverview, Failed> {
        self.check()?;
        Ok(ScorecardOverview {
            standing: ScorecardStanding::Ready {
                is_pushed: Some(false),
                still_failing: Some("cargo test".into()),
            },
            tests: Some(ScorecardTestsStand::Ran {
                state: ScorecardTestsState::Failing,
                command: "cargo test".into(),
            }),
            changes: Some(ScorecardChanges {
                additions: 15,
                deletions: 3,
            }),
            rules: Some(ScorecardRulesSummary { corrected: 1 }),
            steers: Some(2),
            tool_calls: Some(8),
            cost_micros: Some(94_000),
            time: Some(ScorecardTimeSpent {
                total_ms: 30_000,
                waited_on_you_ms: 5_000,
                longest_wait: Some(ScorecardLongestWait {
                    ms: 5_000,
                    on: "bash".into(),
                }),
            }),
        })
    }

    async fn tools(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: ScorecardToolAsk,
        _: u32,
    ) -> Result<Vec<ScorecardToolSection>, Failed> {
        self.check()?;
        Ok(vec![ScorecardToolSection {
            id: ScorecardToolSectionId::Failing,
            count: 1,
            groups: ScorecardPart {
                items: vec![ScorecardToolGroup {
                    key: "command:cargo test".into(),
                    kind: ScorecardToolGroupKind::Command,
                    target: "cargo test".into(),
                    runs: 3,
                    failures: 2,
                    is_failing: true,
                    latest: ScorecardToolRun {
                        id: "t2:c1".into(),
                        turn: 2,
                        turn_text: "Fix test".into(),
                        spot: ScorecardSpot {
                            turn_id: "t2".into(),
                            tool_call_id: Some("c1".into()),
                        },
                        end: ScorecardToolRunEnd::Failed {
                            why: Some(ScorecardToolFailure::ExitCode),
                        },
                    },
                }],
                more: Some(ScorecardMore {
                    left: 1,
                    cursor: "command:cargo test".into(),
                }),
            },
        }])
    }

    async fn more_tools(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: ScorecardToolAsk,
        _: ScorecardToolSectionId,
        _: String,
        _: u32,
    ) -> Result<ScorecardPart<ScorecardToolGroup>, Failed> {
        self.check()?;
        Ok(ScorecardPart {
            items: Vec::new(),
            more: None,
        })
    }

    async fn runs(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: String,
        _: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed> {
        self.check()?;
        Ok(ScorecardPart {
            items: vec![ScorecardToolRun {
                id: "t1:c0".into(),
                turn: 1,
                turn_text: "Start".into(),
                spot: ScorecardSpot {
                    turn_id: "t1".into(),
                    tool_call_id: Some("c0".into()),
                },
                end: ScorecardToolRunEnd::NotRun {
                    by: ScorecardToolNotRunBy::You,
                },
            }],
            more: None,
        })
    }

    async fn more_runs(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: String,
        _: String,
        _: u32,
    ) -> Result<ScorecardPart<ScorecardToolRun>, Failed> {
        self.check()?;
        Ok(ScorecardPart {
            items: Vec::new(),
            more: None,
        })
    }

    async fn rules(
        &self,
        _: ConversationCaller,
        _: ConversationId,
    ) -> Result<Vec<ScorecardRule>, Failed> {
        self.check()?;
        Ok(vec![ScorecardRule {
            id: "r1".into(),
            rev: 3,
            text: "Use Cedar".into(),
            state: ScorecardRuleState::Followed,
            uses: vec![ScorecardRuleUse {
                id: "u1".into(),
                turn: 1,
                note: "Evaluated policy".into(),
                spot: ScorecardSpot {
                    turn_id: "t1".into(),
                    tool_call_id: None,
                },
            }],
        }])
    }

    async fn steers(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        ask: ScorecardSteerAsk,
        _: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed> {
        self.check()?;
        *self.last_steer_ask.lock().unwrap() = Some(ask);
        Ok(ScorecardPart {
            items: vec![
                ScorecardSteer {
                    id: "s-person".into(),
                    kind: SteerKind::Steered,
                    origin: ScorecardSteerOrigin {
                        kind: SteerOriginKind::Person,
                        detail: Some("computer".into()),
                    },
                    words: Some("Check Cedar policy".into()),
                    at_ms: 1_700_000_000_000,
                    sent_at_ms: None,
                    chat_title: "Scorecard work".into(),
                    before: "Editing access.rs".into(),
                    target: Some("access.rs".into()),
                    after: Some("Used ScorecardPolicyEvaluator".into()),
                },
                ScorecardSteer {
                    id: "s-workflow".into(),
                    kind: SteerKind::ChangedPlan,
                    origin: ScorecardSteerOrigin {
                        kind: SteerOriginKind::Workflow,
                        detail: Some("wf-nightly".into()),
                    },
                    words: Some("Re-run nightly suite".into()),
                    at_ms: 1_699_999_999_000,
                    sent_at_ms: Some(1_700_000_005_000),
                    chat_title: "Scorecard work".into(),
                    before: "Nightly check".into(),
                    target: None,
                    after: None,
                },
            ],
            more: None,
        })
    }

    async fn more_steers(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: ScorecardSteerAsk,
        _: String,
        _: u32,
    ) -> Result<ScorecardPart<ScorecardSteer>, Failed> {
        self.check()?;
        Ok(ScorecardPart {
            items: Vec::new(),
            more: None,
        })
    }

    async fn send_steers(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        send: ScorecardSteerSend,
    ) -> Result<String, Failed> {
        self.check()?;
        *self.last_send.lock().unwrap() = Some(send);
        Ok(STARTED_CHAT.to_owned())
    }

    async fn mark_steers_evaluated(
        &self,
        _: ConversationCaller,
        _: Option<String>,
        steer_ids: Vec<String>,
    ) -> Result<u32, Failed> {
        self.check()?;
        Ok(u32::try_from(steer_ids.len()).unwrap_or(0))
    }
}

fn told<E: ErrorCode>(refused: Refused<E>) -> (String, Applied) {
    let (applied, reason): (_, &dyn ErrorCode) = match &refused {
        Refused::Because(own) => (Applied::No, own),
        Refused::Unknown(own) => (Applied::Unknown, own),
        Refused::Shared(shared) => (Applied::No, shared),
        Refused::UnknownShared(shared) => (Applied::Unknown, shared),
    };
    (reason.code().to_owned(), applied)
}

async fn on<M: Method>(area: &ScorecardArea, params: Value) -> Result<Value, (String, Applied)>
where
    ScorecardArea: Handle<M>,
{
    let params = serde_json::from_value(params).unwrap();
    let answer = Handle::<M>::handle(area, &owner(person("person", "org")), params).await;
    Ok(serde_json::to_value(answer.map_err(told)?).unwrap())
}

#[tokio::test]
async fn scorecard_handlers_serialize_overview_tools_runs_rules_and_origin_steers() {
    let backend = Arc::new(FakeBackend::ok());
    let area = ScorecardArea {
        door: Arc::new(Door(None)),
        scorecard: backend.clone(),
    };

    let overview = on::<ScorecardGetOverview>(&area, json!({ "sessionId": CHAT }))
        .await
        .unwrap();
    assert_eq!(overview["standing"]["state"], "ready");
    assert_eq!(overview["standing"]["isPushed"], false);
    assert_eq!(overview["tests"]["state"], "failing");
    assert_eq!(overview["rules"]["corrected"], 1);
    assert_eq!(overview["costMicros"], 94_000);
    assert_eq!(overview["time"]["waitedOnYouMs"], 5_000);

    let tools = on::<ScorecardListTools>(
        &area,
        json!({
            "sessionId": CHAT,
            "ask": { "find": "", "show": "everything" },
            "limit": 10
        }),
    )
    .await
    .unwrap();
    assert_eq!(tools["items"][0]["id"], "failing");
    assert_eq!(tools["items"][0]["count"], 1);
    assert_eq!(tools["items"][0]["groups"]["left"], 1);

    let runs = on::<ScorecardListRuns>(
        &area,
        json!({ "sessionId": CHAT, "groupKey": "command:cargo test", "limit": 10 }),
    )
    .await
    .unwrap();
    assert_eq!(runs["items"][0]["end"]["state"], "not_run");
    assert_eq!(runs["items"][0]["end"]["by"], "you");

    let rules = on::<ScorecardListRules>(&area, json!({ "sessionId": CHAT }))
        .await
        .unwrap();
    assert_eq!(rules["items"][0]["state"], "followed");

    let steers = on::<ScorecardListSteers>(
        &area,
        json!({
            "sessionId": CHAT,
            "ask": {
                "place": "project",
                "kind": "any",
                "days": 7,
                "isUnsentOnly": false,
                "origin": "human"
            },
            "limit": 20
        }),
    )
    .await
    .unwrap();
    assert_eq!(steers["items"][0]["origin"]["kind"], "person");
    assert_eq!(steers["items"][1]["origin"]["kind"], "workflow");
    let captured_ask = backend.last_steer_ask.lock().unwrap().clone().unwrap();
    assert_eq!(captured_ask.place, ScorecardSteerPlace::Project);
    assert_eq!(captured_ask.origin.as_deref(), Some("human"));

    let sent = on::<ScorecardSendSteers>(
        &area,
        json!({
            "sessionId": CHAT,
            "requestId": "req-1",
            "steerIds": ["s-person"],
            "prompt": "Summarize steers",
            "agentId": "claude",
            "place": "session"
        }),
    )
    .await
    .unwrap();
    assert_eq!(sent["sessionId"], STARTED_CHAT);

    let marked = on::<ProjectsMarkSteersEvaluated>(
        &area,
        json!({
            "requestId": "req-eval-1",
            "steerIds": ["s-person", "s-workflow"]
        }),
    )
    .await
    .unwrap();
    assert_eq!(marked["marked"], 2);
}

#[tokio::test]
async fn scorecard_handlers_map_moved_cursor_and_door_refusals() {
    let moved_area = ScorecardArea {
        door: Arc::new(Door(None)),
        scorecard: Arc::new(FakeBackend::err(Code::Moved, Applied::No)),
    };
    let err = on::<ScorecardListMoreTools>(
        &moved_area,
        json!({
            "sessionId": CHAT,
            "ask": { "find": "", "show": "everything" },
            "section": "command",
            "after": "stale",
            "limit": 10
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(err, ("moved".to_owned(), Applied::No));

    let err_runs = on::<ScorecardListMoreRuns>(
        &moved_area,
        json!({
            "sessionId": CHAT,
            "groupKey": "command:cargo test",
            "after": "stale",
            "limit": 10
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(err_runs, ("moved".to_owned(), Applied::No));

    let err_steers = on::<ScorecardListMoreSteers>(
        &moved_area,
        json!({
            "sessionId": CHAT,
            "ask": { "place": "session", "kind": "any", "isUnsentOnly": false },
            "after": "stale",
            "limit": 10
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(err_steers, ("moved".to_owned(), Applied::No));

    let shut_area = ScorecardArea {
        door: Arc::new(Door(Some("not_allowed"))),
        scorecard: Arc::new(FakeBackend::ok()),
    };
    let denied = on::<ScorecardGetOverview>(&shut_area, json!({ "sessionId": CHAT }))
        .await
        .unwrap_err();
    assert_eq!(denied, ("not_allowed".to_owned(), Applied::No));

    let eval_denied_area = ScorecardArea {
        door: Arc::new(Door(None)),
        scorecard: Arc::new(FakeBackend::err(Code::CapabilitiesRefused, Applied::No)),
    };
    let eval_denied = on::<ProjectsMarkSteersEvaluated>(
        &eval_denied_area,
        json!({
            "requestId": "req-eval-1",
            "projectId": "proj-1",
            "steerIds": ["st-1"]
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(eval_denied, ("not_allowed".to_owned(), Applied::No));
}

#[tokio::test]
async fn egress_session_costs_sums_complete_pages_and_returns_none_when_page_cap_is_incomplete() {
    use nessa_agent_launch::{
        protocol::{OriginKind, Payer, PayerKind},
        spec::EgressProvider,
    };
    use nessa_auth_ports::domain::OrganizationId;
    use nessa_deployment_core::{Epoch, StoreIncarnation};
    use nessa_gateway_scorecard::EgressSessionCosts;
    use nessa_model_egress::{
        application::{AccountsAt, EgressStoreError, RowPage, RowQuery, UsageRead},
        domain::{CostMicros, LedgerOutcome, LedgerRow, RequestId, RunRef},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct PagedUsage {
        pages_before_end: Option<usize>,
        calls: AtomicUsize,
    }

    fn sample_row(idx: u8, cost_micros: i64) -> LedgerRow {
        LedgerRow {
            request_id: RequestId::v7(1_000, [idx; 10]),
            run: RunRef {
                store: StoreIncarnation::parse("00000000-0000-4000-8000-000000000099").unwrap(),
                conversation: CHAT.to_owned(),
                turn: "turn-1".to_owned(),
                run_epoch: Epoch::new(1).unwrap(),
            },
            provider_request_id: None,
            organization: "org".to_owned(),
            owning_group: "grp".to_owned(),
            initiator: "person".to_owned(),
            origin_kind: OriginKind::Person,
            payer: Payer {
                kind: PayerKind::Organization,
                group: "org".to_owned(),
                fallback: false,
            },
            provider: EgressProvider::Anthropic,
            model: "claude-opus".to_owned(),
            usage: None,
            cost: CostMicros::new(cost_micros).unwrap(),
            reserved: CostMicros::ZERO,
            price_version: "v1".to_owned(),
            outcome: LedgerOutcome::Settled,
            admitted_at_ms: 1_000,
            settled_at_ms: Some(2_000),
        }
    }

    #[async_trait]
    impl UsageRead for PagedUsage {
        async fn rows(&self, _query: &RowQuery) -> Result<RowPage, EgressStoreError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            let done = self.pages_before_end.is_some_and(|n| call + 1 >= n);
            Ok(RowPage {
                rows: vec![sample_row(u8::try_from(call).unwrap_or(0), 1_500)],
                next: (!done).then(|| format!("cursor-{}", call + 1)),
            })
        }

        async fn accounts(&self) -> Result<AccountsAt, EgressStoreError> {
            Ok(AccountsAt {
                now_ms: 0,
                accounts: Vec::new(),
            })
        }

        async fn spend(&self) -> Result<AccountsAt, EgressStoreError> {
            Ok(AccountsAt {
                now_ms: 0,
                accounts: Vec::new(),
            })
        }
    }

    let org = OrganizationId::new("org").unwrap();
    let chat = ConversationId::new(CHAT).unwrap();

    let complete_reader = EgressSessionCosts(Arc::new(PagedUsage {
        pages_before_end: Some(2),
        calls: AtomicUsize::new(0),
    }));
    assert_eq!(
        nessa_conversation::application::SessionCostReader::conversation_cost_micros(
            &complete_reader,
            &org,
            &chat,
        )
        .await
        .unwrap(),
        Some(3_000)
    );

    let truncated_reader = EgressSessionCosts(Arc::new(PagedUsage {
        pages_before_end: None,
        calls: AtomicUsize::new(0),
    }));
    assert_eq!(
        nessa_conversation::application::SessionCostReader::conversation_cost_micros(
            &truncated_reader,
            &org,
            &chat,
        )
        .await
        .unwrap(),
        None
    );
}
