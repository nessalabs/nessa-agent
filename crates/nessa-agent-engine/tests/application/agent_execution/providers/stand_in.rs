use super::super::support::*;
use nessa_agent_engine::agent_execution::providers::{
    contract_tests::{agent_program_contract, ProgramHarness},
    stand_in::{Conduct, StandInAgent, WORKING},
};
use nessa_session_store::InMemoryStorage;
use std::time::Duration;

struct StandIns;

impl ProgramHarness for StandIns {
    fn program(&self, conduct: Conduct) -> Arc<dyn AgentProvider> {
        Arc::new(StandInAgent::new(capabilities()).then([conduct; 4]))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_program_004_stand_in() {
    agent_program_contract(&StandIns).await;
}

fn turn(id: &str) -> ExecutionRequest {
    ExecutionRequest {
        execution_id: ExecutionId::new(id).unwrap(),
        user_message: UserMessage::text_only(PromptText::new(id).unwrap()),
        estimated_input_tokens: 1,
        reserved_output_tokens: 100,
    }
}

async fn agent_running(program: Arc<StandInAgent>) -> Agent {
    let manager = SessionManager::open(
        Some(SessionId::new("conversation").unwrap()),
        Arc::new(InMemoryStorage::new()),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    attached_agent(program, manager).await.unwrap()
}

async fn invoke(agent: &Agent, id: &str) -> Result<ExecutionOutcome, AgentError> {
    tokio::time::timeout(
        Duration::from_secs(20),
        agent.invoke(turn(id), Submitter::owner(close_action())),
    )
    .await
    .expect("the turn settles")
}

#[tokio::test]
async fn spec_program_007_broken_turns_settle() {
    for (conduct, said) in [
        (Conduct::Dies, None),
        (Conduct::Malformed, None),
        (Conduct::LosesAnswer, Some(WORKING)),
    ] {
        let program = Arc::new(StandInAgent::new(capabilities()).then([Conduct::Answers, conduct]));
        let agent = agent_running(program.clone()).await;
        assert_eq!(
            invoke(&agent, "first").await,
            Ok(ExecutionOutcome::Completed)
        );

        let broken = invoke(&agent, "broken").await;
        let Err(AgentError::ExecutionObservation {
            error,
            execution_result: Some(result),
        }) = &broken
        else {
            panic!("{conduct:?}: {broken:?}");
        };
        match conduct {
            Conduct::Malformed => assert!(matches!(**error, AgentError::Protocol(_))),
            _ => assert!(matches!(**error, AgentError::Transport(_))),
        }
        assert_eq!(**result, Err((**error).clone()), "{conduct:?}");

        let saved = agent.session_manager().snapshot().await.unwrap();
        assert_eq!(saved.invocations.len(), 2, "{conduct:?}");
        assert_eq!(saved.invocations[1].result, Some(broken), "{conduct:?}");
        let events: Vec<_> = saved.invocations[1]
            .events
            .iter()
            .map(|event| event.update().clone())
            .collect();
        let expected: Vec<_> = said
            .map(|text| ExecutionUpdate::Message(MessageChunk::text(text)))
            .into_iter()
            .collect();
        assert_eq!(events, expected, "{conduct:?}");
        assert_eq!(program.received().len(), 2, "{conduct:?}: sent once");
        agent.close(close_action()).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_program_007_stalled_turn_ends_with_close() {
    let program = Arc::new(StandInAgent::new(capabilities()).then([Conduct::Stalls]));
    let agent = agent_running(program.clone()).await;
    let running = tokio::spawn({
        let agent = agent.clone();
        async move { invoke(&agent, "stalled").await }
    });
    tokio::time::timeout(Duration::from_secs(20), async {
        while program.received().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    agent.close(close_action()).await.unwrap();
    assert_eq!(running.await.unwrap(), Ok(ExecutionOutcome::Cancelled));
    let saved = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(
        saved.invocations[0].result,
        Some(Ok(ExecutionOutcome::Cancelled))
    );
    assert_eq!(program.received().len(), 1);
}
