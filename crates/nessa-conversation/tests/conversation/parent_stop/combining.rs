use super::*;
use crate::application::AsksToCombine;
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_ports::agent_execution::{executions::ExecutionUpdate, providers};

const TURN: &str = "combine-1";

impl Family {
    fn asks(&self, turn: &str, bare: &[&str]) -> AsksToCombine {
        let asks = AsksToCombine {
            turn: turn.into(),
            work: "a".repeat(40),
            target: "b".repeat(40),
            into: "main".into(),
            marked: vec!["lines.txt".into()],
            bare: bare.iter().map(|file| (*file).into()).collect(),
        };
        *self.copies.carries.lock().unwrap() = Some(WorkCarried::Asks(asks.clone()));
        *self.copies.open.lock().unwrap() = Some(StillOpen {
            asked: AskedTurn {
                asked_in: self.parent.clone(),
                turn: turn.into(),
            },
            marked: asks.marked.clone(),
            bare: asks.bare.clone(),
            needs_press: false,
        });
        asks
    }

    async fn presses(&self, bare: &[&str]) -> oneshot::Sender<()> {
        self.asks(TURN, bare);
        let (release, gate) = oneshot::channel();
        *self.provider.execution_gate.lock().unwrap() = Some(gate);
        let started = self.provider.execution_started.notified();
        let pressed = self.adds(&self.parent).await.unwrap();
        let WorkOutcome::Combining(files) = pressed else {
            panic!("{pressed:?}");
        };
        assert_eq!(files.len(), 1 + bare.len());
        tokio::time::timeout(TURN_HOLD_HANG, started).await.unwrap();
        release
    }

    fn solves(&self) {
        let mut open = self.copies.open.lock().unwrap();
        open.as_mut().unwrap().marked.clear();
    }

    async fn looks(&self) -> (bool, Vec<String>) {
        let work = self.service.work(&self.parent, &caller("look")).await;
        let work = work.unwrap().unwrap();
        (work.combining, work.unsolved)
    }

    async fn is_over(&self) {
        let over = tokio::time::timeout(TURN_HOLD_HANG, async {
            while self.looks().await.0 {
                tokio::task::yield_now().await;
            }
        });
        over.await.unwrap();
    }

    async fn adds_by_itself(&self) {
        let added = tokio::time::timeout(TURN_HOLD_HANG, async {
            while self.copies.combined.lock().unwrap().is_empty() {
                tokio::task::yield_now().await;
            }
        });
        added.await.unwrap();
        assert_eq!(*self.copies.combined.lock().unwrap(), [TURN]);
    }

    async fn rests(&self) {
        let idle = async {
            while self.service.holds_work(&self.parent).await.unwrap() {
                tokio::task::yield_now().await;
            }
        };
        tokio::time::timeout(TURN_HOLD_HANG, idle).await.unwrap();
    }

    fn says(&self) -> Vec<String> {
        let said = self.provider.messages.lock().unwrap();
        said.iter().map(|one| format!("{one:?}")).collect()
    }
}

#[tokio::test]
async fn spec_combine_002_one_message_for_a_press() {
    let family = Family::new().await;
    let work = family.presses(&["gone.txt"]).await;
    let said = family.says();
    assert_eq!(said.len(), 1, "{said:?}");
    for part in [
        "lines.txt",
        "gone.txt",
        "have no marks",
        &"a".repeat(40),
        &"b".repeat(40),
    ] {
        assert!(said[0].contains(part), "{part}: {said:?}");
    }
    work.send(()).unwrap();
    family.is_over().await;
    family.looks().await;
    assert_eq!(family.says().len(), 1);
    family.end().await;
}

#[tokio::test]
async fn spec_combine_002_not_sent_then_asked_again() {
    let family = Family::new().await;
    family.asks(&"x".repeat(5_000), &["gone.txt"]);
    let files = vec!["lines.txt".to_owned(), "gone.txt".to_owned()];
    let refused = family.adds(&family.parent).await.unwrap();
    assert_eq!(refused, WorkOutcome::Conflict(files.clone()));
    assert_eq!(family.looks().await, (false, files));
    let work = family.presses(&[]).await;
    let asked = family.copies.asked.lock().unwrap().clone();
    assert_eq!(asked.last().unwrap().over, None);
    drop(work);
    family.end().await;
}

#[tokio::test]
async fn spec_combine_003_a_turn_that_failed_is_asked_again() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    family.provider.turn_cancel.store(true, Ordering::SeqCst);
    let work = family.presses(&["gone.txt"]).await;
    let storage = service.commands().unwrap();
    let stopped = service.stop_command(storage, parent.clone(), caller("stop"), TURN.into());
    stopped.await.unwrap();
    let finished = ExecutionUpdate::Finished(ExecutionOutcome::Cancelled);
    *family.provider.execution_updates.lock().unwrap() = vec![finished];
    *family.provider.execution_reply.lock().unwrap() = Some(
        providers::ProviderExecutionReply::Finished(providers::ExecutionReport::new(
            Some(Ok(ExecutionOutcome::Cancelled)),
            None,
            providers::ProviderSessionState::Usable,
        )),
    );
    work.send(()).unwrap();
    family.is_over().await;
    let files = vec!["lines.txt".to_owned(), "gone.txt".to_owned()];
    assert_eq!(family.looks().await, (false, files));
    family.solves();
    assert_eq!(family.looks().await.1, ["gone.txt"]);
    assert!(family.copies.combined.lock().unwrap().is_empty());
    family.adds_when_all_are_idle(parent).await;
    let asked = family.copies.asked.lock().unwrap().clone();
    assert_eq!(asked.last().unwrap().over, None);
    family.end().await;
}

#[tokio::test]
async fn spec_combine_004_added_by_itself() {
    let family = Family::new().await;
    let work = family.presses(&[]).await;
    assert_eq!(family.looks().await, (true, Vec::new()));
    assert!(family.copies.combined.lock().unwrap().is_empty());
    family.solves();
    work.send(()).unwrap();
    family.adds_by_itself().await;
    assert_eq!(family.looks().await, (false, Vec::new()));
    family.end().await;
}

#[tokio::test]
async fn spec_combine_004_a_later_message_waits_for_the_person() {
    for (by_thread, turn, mode) in [
        (false, "later", SubmissionMode::Queue),
        (false, "later", SubmissionMode::Steer),
        (true, "later", SubmissionMode::Queue),
        (true, TURN, SubmissionMode::Queue),
    ] {
        let family = Family::new().await;
        let (service, parent) = (&family.service, &family.parent);
        let steers = &family.provider;
        steers.inject_steers.store(true, Ordering::SeqCst);
        steers.native_steering.store(true, Ordering::SeqCst);
        let work = family.presses(&[]).await;
        let child = id();
        family.starts_from(TURN, child.clone()).await;
        let to = if by_thread { &child } else { parent };
        let says = message("wait, don't add it yet");
        let sent = service.submit(to.clone(), caller("later"), turn.into(), says, mode);
        sent.await.unwrap();
        work.send(()).unwrap();
        family.is_over().await;
        family.solves();
        family.rests().await;
        assert_eq!(family.looks().await, (false, Vec::new()));
        assert!(family.copies.combined.lock().unwrap().is_empty());
        family.adds_when_all_are_idle(parent).await;
        let asked = family.copies.asked.lock().unwrap().clone();
        assert_eq!(asked.last().unwrap().over.as_deref(), Some(TURN));
        family.end().await;
    }
}

#[tokio::test]
async fn spec_combine_004_looked_at_when_read() {
    let family = Family::new().await;
    let work = hold_turn(&family.service, &family.provider, &family.parent, TURN).await;
    work.send(()).unwrap();
    family.adds_when_all_are_idle(&family.parent).await;
    assert!(family.copies.combined.lock().unwrap().is_empty());
    family.asks(TURN, &[]);
    assert_eq!(family.looks().await, (false, vec!["lines.txt".to_owned()]));
    let needs_press = || {
        let open = family.copies.open.lock().unwrap();
        open.as_ref().unwrap().needs_press
    };
    let tried = async {
        while !needs_press() {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(TURN_HOLD_HANG, tried).await.unwrap();
    family.solves();
    assert_eq!(family.looks().await, (false, Vec::new()));
    assert!(family.copies.combined.lock().unwrap().is_empty());
    family.asks(TURN, &[]);
    family.solves();
    assert_eq!(family.looks().await, (true, Vec::new()));
    family.adds_by_itself().await;
    family.end().await;
}

#[tokio::test]
async fn spec_combine_006_says_that_it_combines() {
    let family = Family::new().await;
    let work = family.presses(&["gone.txt"]).await;
    let child = id();
    family.starts_from(TURN, child.clone()).await;
    for chat in [&family.parent, &child] {
        let stands = family.service.work(chat, &caller("look")).await;
        let stands = stands.unwrap().unwrap();
        assert!(stands.combining);
        assert!(stands.unsolved.is_empty());
    }
    drop(work);
    family.end().await;
}

#[tokio::test]
async fn spec_combine_006_still_combines_while_a_thread_works() {
    let family = Family::new().await;
    let work = family.presses(&[]).await;
    let child = id();
    family.starts_from(TURN, child.clone()).await;
    let gate = family
        .service
        .inner
        .records
        .mode_changes()
        .lock(&child)
        .await;
    family.solves();
    work.send(()).unwrap();
    family.rests().await;
    assert_eq!(family.looks().await, (true, Vec::new()));
    assert!(family.copies.combined.lock().unwrap().is_empty());
    drop(gate);
    let added = async {
        while family.copies.combined.lock().unwrap().is_empty() {
            family.looks().await;
        }
    };
    tokio::time::timeout(TURN_HOLD_HANG, added).await.unwrap();
    family.end().await;
}

#[tokio::test]
async fn spec_combine_004_a_later_message_that_waited_for_the_press() {
    let family = Family::new().await;
    let parent = family.parent.clone();
    let work = hold_turn(&family.service, &family.provider, &parent, TURN).await;
    let gate = family
        .service
        .inner
        .records
        .mode_changes()
        .lock(&parent)
        .await;
    let says = message("wait, don't add it yet");
    let service = family.service.clone();
    let sent = service.submit(
        parent.clone(),
        caller("later"),
        "later".into(),
        says,
        SubmissionMode::Queue,
    );
    let mut sent = Box::pin(sent);
    let waited = tokio::time::timeout(std::time::Duration::from_millis(50), &mut sent);
    assert!(waited.await.is_err());
    family.asks(TURN, &[]);
    drop(gate);
    sent.await.unwrap();
    let needs_press = family
        .copies
        .open
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .needs_press;
    assert!(needs_press);
    drop(work);
    family.end().await;
}

#[tokio::test]
async fn spec_combine_004_an_event_is_no_message_from_a_person() {
    let family = Family::new().await;
    let work = family.presses(&[]).await;
    let child = id();
    family.starts_from(TURN, child.clone()).await;
    let from = ConversationCaller {
        surface_id: "event:deploys".into(),
        ..caller("event")
    };
    let says = message("deployed");
    let sent = family
        .service
        .submit(child, from, "event".into(), says, SubmissionMode::Queue);
    sent.await.unwrap();
    let needs_press = family
        .copies
        .open
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .needs_press;
    assert!(!needs_press);
    drop(work);
    family.end().await;
}
