use std::time::Duration;

use super::*;
use crate::testing::{kept_skill, EVERYONE};
use nessa_agent_ports::agent_execution::traces::{
    ContentCapture, FinishReason, PermissionFact, ToolFact, ToolProgress, TraceRecorder,
    TurnIdentity,
};
use nessa_agent_ports::clock::ClockSleep;
use nessa_conversation::application::ExactVersion;
use nessa_definitions::application::{KeptTurn, TurnsAsked};
use nessa_definitions::domain::{DefinitionId, Kind, Name};

struct Origin;

impl Clock for Origin {
    fn now(&self) -> ClockInstant {
        ClockInstant::from_origin(Duration::ZERO)
    }

    fn unix_ms_at(&self, at: ClockInstant) -> u64 {
        1_000_000 + u64::try_from(at.since_origin().as_millis()).unwrap()
    }

    fn sleep_until(&self, _: ClockInstant) -> ClockSleep {
        Box::pin(async {})
    }
}

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn start() -> SavedStart {
    SavedStart {
        organization: EVERYONE.0.into(),
        person: EVERYONE.1.into(),
        agent: None,
        skills: vec![ExactVersion {
            name: "review".into(),
            version: 1,
        }],
    }
}

fn run(
    recorder: &mut TraceRecorder,
    turn: &str,
    tools: &[(&str, ToolProgress)],
    end: FinishReason,
) {
    let who = TurnIdentity::new("chat", turn, "vendor", "agent", "some-model", None);
    recorder.begin_turn(ms(10), who, "words that must not be kept");
    for (id, progress) in tools {
        let fact = |progress| ToolFact::new(*id, "Read", "function", progress, None, None);
        recorder.tool(ms(20), fact(ToolProgress::Running));
        recorder.tool(ms(30), fact(*progress));
    }
    recorder.finish(ms(50), end);
}

#[tokio::test]
async fn spec_defs_016_each_turn_is_told_once_with_how_it_ended() {
    let (_folder, definitions) = kept_skill().await;
    let numbers = TurnNumbers::new(definitions.clone());
    let chat = Arc::new(numbers.of_chat(&start(), Arc::new(Origin)));
    let seen = Arc::new(Readers(vec![chat]));
    let mut recorder = TraceRecorder::new(seen, ContentCapture::off());
    let tools = [
        ("one", ToolProgress::Completed),
        ("two", ToolProgress::Failed),
    ];
    run(&mut recorder, "1", &tools, FinishReason::Stop);
    run(&mut recorder, "2", &[], FinishReason::Cancelled);
    run(&mut recorder, "3", &tools[..1], FinishReason::Length);
    let who = TurnIdentity::new("chat", "4", "vendor", "agent", "some-model", None);
    recorder.begin_turn(ms(10), who, "");
    let asked = |id: &str, progress| ToolFact::new(id, "Shell", "function", progress, None, None);
    recorder.tool(ms(20), asked("refused", ToolProgress::Running));
    let answer = PermissionFact::Answered {
        id: "review".into(),
        tool_id: "refused".into(),
        effect: "deny".into(),
        decider: "person".into(),
    };
    recorder.permission(ms(25), answer);
    recorder.tool(ms(30), asked("refused", ToolProgress::Failed));
    recorder.tool(ms(35), asked("open", ToolProgress::Running));
    recorder.finish(ms(50), FinishReason::Failed);
    drop(recorder);
    drop(numbers);

    let owner = owner_of(&start());
    let review = DefinitionId {
        kind: Kind::Skill,
        name: Name::new("review").unwrap(),
    };
    let asked = TurnsAsked {
        version: None,
        before: None,
        most: 10,
    };
    let told = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let page = definitions.turns(&owner, &review, asked).await;
            let rows = page.unwrap().unwrap().rows;
            if rows.len() == 4 {
                return rows;
            }
            tokio::task::yield_now().await;
        }
    });
    let told = told.await.unwrap();
    let said = |kept: &KeptTurn| {
        let turn = &kept.turn;
        let ended = (turn.outcome, turn.error.clone());
        let tools = (turn.tool_calls, turn.tool_failures, turn.tool_denials);
        (turn.turn.clone(), ended, tools)
    };
    assert_eq!(
        told.iter().map(said).collect::<Vec<_>>(),
        [
            (
                "4".into(),
                (Outcome::Failed, Some("turn_failed".into())),
                (2, 0, 1)
            ),
            (
                "3".into(),
                (Outcome::Failed, Some("output_limit".into())),
                (1, 0, 0)
            ),
            ("2".into(), (Outcome::Stopped, None), (0, 0, 0)),
            ("1".into(), (Outcome::Finished, None), (2, 1, 0)),
        ]
    );
    let first = &told[3].turn;
    assert_eq!((first.ended_at_ms, first.duration_ms), (1_000_050, 40));
    assert_eq!(first.chat, "chat");
    assert_eq!(first.model.as_deref(), Some("some-model"));
}

#[tokio::test]
async fn spec_defs_016_a_turn_that_finds_no_room_is_left_out() {
    let (_folder, definitions) = kept_skill().await;
    let numbers = TurnNumbers::new(definitions.clone());
    let chat = Arc::new(numbers.of_chat(&start(), Arc::new(Origin)));
    let mut recorder = TraceRecorder::new(chat, ContentCapture::off());
    for turn in 0..WAITING_TURNS + 5 {
        run(&mut recorder, &turn.to_string(), &[], FinishReason::Stop);
    }
    assert_eq!(numbers.0.capacity(), 0);
}
