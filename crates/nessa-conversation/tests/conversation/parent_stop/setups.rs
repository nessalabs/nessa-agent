use super::*;
use crate::application::{
    AskToSetBack, DatabaseOutcome, SetupAnswerAsk, SetupChange, SetupOutcome,
};
use crate::domain::{ChatDatabase, MissingDatabase, SetupStands, SetupTrouble};
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_ports::agent_execution::sessions::NoteState;

impl ChatSetups for OneCopy {
    fn stands(&self, chat: &ConversationId) -> Result<Option<ChatSetup>, ConversationError> {
        let setup = self.setup.lock().unwrap().clone();
        Ok(setup.filter(|_| *chat == self.chat))
    }
    fn wait(
        &self,
        chat: ConversationId,
        _: Duration,
    ) -> EnvironmentFuture<'_, Result<Option<ChatSetup>, ConversationError>> {
        Box::pin(async move { self.stands(&chat) })
    }
    fn answer(
        &self,
        ask: SetupAnswerAsk,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let said = format!("{}: {} {}", ask.initiator, ask.commands[0], ask.allows);
            self.answered.lock().unwrap().push((ask.chat, said));
            Ok(SetupOutcome::Done)
        })
    }
    fn try_again(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let said = format!("{initiator}: again");
            self.answered.lock().unwrap().push((chat, said));
            Ok(SetupOutcome::Done)
        })
    }
    fn close(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let said = format!("{initiator}: close");
            self.answered.lock().unwrap().push((chat, said));
            Ok(SetupOutcome::Done)
        })
    }
}

fn one(stands: SetupStands) -> ChatSetup {
    ChatSetup {
        commands: vec!["npm ci".into()],
        folder: None,
        is_closed: false,
        stands,
    }
}

impl Family {
    fn is(&self, stands: SetupStands) {
        *self.copies.setup.lock().unwrap() = Some(one(stands));
    }

    async fn told(&self, turn: &str) -> Vec<String> {
        let (service, parent) = (&self.service, &self.parent);
        let work = hold_turn(service, &self.provider, parent, turn).await;
        work.send(()).unwrap();
        let live = service.resolve(parent, &caller(turn)).await.unwrap();
        let assigned = NoteState::Assigned(ExecutionId::new(turn).unwrap());
        let snapshot = live.agent.session().snapshot().await.unwrap();
        let notes = snapshot.notes.iter().zip(snapshot.note_states());
        let of_turn = notes.filter(|(_, state)| *state == assigned);
        of_turn
            .map(|(note, _)| note.text.as_str().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn spec_wtsetup_003_the_agent_is_told() {
    let family = Family::new().await;
    assert_eq!(family.told("before").await, Vec::<String>::new());
    family.is(SetupStands::Asks);
    assert_eq!(family.told("asks").await, Vec::<String>::new());
    for stands in [
        SetupStands::Running { at: 0 },
        SetupStands::Failed {
            at: 0,
            trouble: SetupTrouble::DiskFull,
            said: "no".into(),
        },
        SetupStands::Done,
    ] {
        let told = one(stands.clone()).told().unwrap();
        family.is(stands);
        let turn = format!("turn-{}", told.len());
        family.adds_when_all_are_idle(&family.parent).await;
        assert_eq!(family.told(&turn).await, [told]);
        family.adds_when_all_are_idle(&family.parent).await;
        let again = family.told(&format!("{turn}-again")).await;
        assert_eq!(again, Vec::<String>::new());
    }
    *family.copies.setup.lock().unwrap() = None;
    family.adds_when_all_are_idle(&family.parent).await;
    assert_eq!(family.told("after").await, Vec::<String>::new());
    family.end().await;
}

fn database(path: &str, missing: Option<MissingDatabase>) -> ChatDatabase {
    ChatDatabase {
        is_on_a_server: false,
        name_there: None,
        path: path.into(),
        source: None,
        missing,
        can_be_set_back: true,
        set_back: None,
    }
}

#[tokio::test]
async fn spec_owndata_006_not_while_a_turn_works() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, family.parent.clone());
    let back = |chat: &ConversationId, who: &str| {
        service.set_database_back(
            chat.clone(),
            caller(who),
            ("dev.db".into(), true),
            who.into(),
        )
    };
    let work = hold_turn(service, &family.provider, &parent, "parent").await;
    let child = id();
    family.starts("child", child.clone(), None).await;
    for chat in [&parent, &child] {
        let refused = back(chat, "early").await;
        assert!(matches!(refused, Err(ConversationError::TurnRunning)));
    }
    assert!(family.copies.set_back.lock().unwrap().is_empty());
    work.send(()).unwrap();
    family.adds_when_all_are_idle(&parent).await;
    assert_eq!(back(&child, "late").await.unwrap(), DatabaseOutcome::Done);
    let asked = AskToSetBack {
        chat: parent.clone(),
        path: "dev.db".into(),
        may_replace: true,
        request: "late".into(),
        initiator: "person".into(),
    };
    assert_eq!(*family.copies.set_back.lock().unwrap(), [asked]);
    let work = hold_turn(service, &family.provider, &parent, "again").await;
    assert_eq!(back(&child, "late").await.unwrap(), DatabaseOutcome::Done);
    assert_eq!(family.copies.set_back.lock().unwrap().len(), 1);
    work.send(()).unwrap();
    family.adds_when_all_are_idle(&parent).await;
    family.end().await;
}

#[tokio::test]
async fn spec_owndata_003_the_agent_is_told_before_it_works() {
    let family = Family::new().await;
    let databases = ChatDatabases {
        items: vec![
            database("dev.db", None),
            database("big.db", Some(MissingDatabase::TooLarge)),
        ],
        is_all: true,
    };
    let told = databases.told().unwrap();
    *family.copies.databases.lock().unwrap() = Some(databases);
    assert_eq!(family.told("first").await, [told]);
    family.adds_when_all_are_idle(&family.parent).await;
    assert_eq!(family.told("second").await, Vec::<String>::new());
    *family.copies.databases.lock().unwrap() = None;
    family.adds_when_all_are_idle(&family.parent).await;
    assert_eq!(family.told("third").await, Vec::<String>::new());
    *family.copies.databases.lock().unwrap() = Some(ChatDatabases {
        items: Vec::new(),
        is_all: true,
    });
    family.adds_when_all_are_idle(&family.parent).await;
    let told = family.told("fourth").await;
    assert!(
        told.len() == 1 && told[0].contains("no longer holds"),
        "{told:?}"
    );
    family.end().await;
}

#[tokio::test]
async fn spec_wtsetup_003_the_agent_waits() {
    let family = Family::new().await;
    let work = hold_turn(&family.service, &family.provider, &family.parent, "parent").await;
    let child = id();
    family.starts("child", child.clone(), None).await;
    family.is(SetupStands::Done);
    for chat in [&family.parent, &child] {
        let waited = family.service.wait_for_setup(chat, Duration::ZERO).await;
        assert_eq!(waited.unwrap(), Some(one(SetupStands::Done)));
    }
    *family.places.returned.lock().unwrap() = Some(family.parent.clone());
    let waited = family
        .service
        .wait_for_setup(&family.parent, Duration::ZERO);
    assert_eq!(waited.await.unwrap(), None);
    drop(work);
    family.end().await;
}

#[tokio::test]
async fn spec_wtsetup_007_only_the_owner_asks() {
    let family = Family::new().await;
    let (service, parent) = (&family.service, &family.parent);
    family.is(SetupStands::Asks);
    let mut other = caller("other");
    other.principal_id = PrincipalId::new("other").unwrap();
    assert!(service.setup(parent, &other).await.is_err());
    let yes = || SetupChange::Answer {
        commands: vec!["npm ci".into()],
        allows: true,
    };
    let refused = service.change_setup(parent.clone(), other, yes());
    assert!(refused.await.is_err());
    assert!(family.copies.answered.lock().unwrap().is_empty());

    let seen = service.setup(parent, &caller("look")).await.unwrap();
    assert_eq!(seen, Some(one(SetupStands::Asks)));
    for change in [yes(), SetupChange::TryAgain, SetupChange::Close] {
        let done = service.change_setup(parent.clone(), caller("do"), change);
        assert_eq!(done.await.unwrap(), SetupOutcome::Done);
    }
    let answered = family.copies.answered.lock().unwrap().clone();
    let by_me = |said: &str| (parent.clone(), format!("person: {said}"));
    assert_eq!(
        answered,
        [by_me("npm ci true"), by_me("again"), by_me("close")]
    );
    let closed = ChatSetup {
        is_closed: true,
        ..one(SetupStands::Failed {
            at: 0,
            trouble: SetupTrouble::Unknown,
            said: "no".into(),
        })
    };
    *family.copies.setup.lock().unwrap() = Some(closed.clone());
    assert_eq!(service.setup(parent, &caller("shut")).await.unwrap(), None);
    let waited = service.wait_for_setup(parent, Duration::ZERO).await;
    assert_eq!(waited.unwrap(), Some(closed));
    *family.places.returned.lock().unwrap() = Some(parent.clone());
    let done = service.change_setup(parent.clone(), caller("late"), yes());
    assert_eq!(done.await.unwrap(), SetupOutcome::NothingToAsk);
    family.end().await;
}
