use super::setup_runner::SetupRunner;
use crate::application::{
    AskForStart, AskedTurn as Asked, HeldWork, NotAnswered, NotDone, NotSetBack, NotStarted,
    OwnCopies, Press, SetupView, Setups, StartsFrom, WorkDone,
};
use crate::domain::{
    AwayError, OwnCopy, OwnDatabase, OwnDatabases, SetupCause, SetupStands, WhyMissing,
};
use nessa_conversation::application::{
    background_tasks::BackgroundRunner, AskForBase, AskForWork, AskToSetBack, AskedTurn,
    AsksToCombine, Base, BaseRefused, ChatSetups, ConversationError, DatabaseOutcome,
    EnvironmentFuture, SetupAnswerAsk, SetupOutcome, StillOpen, WorkCarried, WorkChange,
    WorkInCopy, WorkOutcome, WorkStart, WorkingCopies,
};
use nessa_conversation::domain::{
    ChatDatabase, ChatDatabases, ChatSetup, DatabaseSetBack, MissingDatabase,
    SetupStands as Stands, SetupTrouble,
};
use nessa_conversation_core::ConversationId;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub struct ChatWorkingCopies(pub Arc<OwnCopies>);

impl WorkingCopies for ChatWorkingCopies {
    fn start(&self, ask: AskForBase) -> EnvironmentFuture<'_, Result<(), BaseRefused>> {
        Box::pin(async move {
            let chat = ask.chat.to_string();
            let asked = AskForStart {
                chat: chat.clone(),
                folder: ask.folder,
                base: ask.base.map(|base| match base {
                    Base::Branch { branch, own_copy } => StartsFrom::Branch { branch, own_copy },
                    Base::ByItself => StartsFrom::ByItself,
                }),
                about: ask.about.map(|words| words.as_str().to_owned()),
                who: ask.initiator,
            };
            self.0.start(asked).await.map_err(|why| match why {
                NotStarted::NotARepository => BaseRefused::NotARepository,
                NotStarted::BranchNotFound => BaseRefused::BranchNotFound,
                NotStarted::FolderOnOtherBranch => BaseRefused::FolderOnOtherBranch,
                NotStarted::Failed(error) => {
                    tracing::warn!(%error, chat, "a chat can't start where it was asked to");
                    BaseRefused::NotMade
                }
                NotStarted::LeftBehind(error) => {
                    tracing::warn!(%error, chat, "a chat's own copy failed and is not gone yet");
                    BaseRefused::LeftBehind
                }
            })
        })
    }

    fn keeps(&self, chat: &ConversationId) -> Result<bool, ConversationError> {
        self.0.keeps(&chat.to_string()).map_err(|error| {
            tracing::warn!(%error, %chat, "a chat's own copy can't be read");
            ConversationError::PlacementUnreadable
        })
    }

    fn folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        self.0.folder(&chat.to_string()).map_err(|error| {
            tracing::warn!(%error, %chat, "a chat's own copy can't be read");
            ConversationError::PlacementUnreadable
        })
    }

    fn start_of_work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkStart>, ConversationError>> {
        Box::pin(async move {
            let start = self.0.start_of_work(&chat.to_string()).await;
            let start = start.map_err(|error| {
                tracing::warn!(%error, %chat, "where a chat's changes start can't be read");
                ConversationError::Unavailable
            })?;
            Ok(start.map(|start| WorkStart {
                branch: start.branch,
                base: start.base,
            }))
        })
    }

    fn work(
        &self,
        chat: ConversationId,
    ) -> EnvironmentFuture<'_, Result<Option<WorkInCopy>, ConversationError>> {
        Box::pin(async move {
            let stands = self.0.work(&chat.to_string()).await.map_err(|error| {
                tracing::warn!(%error, %chat, "where a chat's work stands can't be read");
                ConversationError::Unavailable
            })?;
            let Some(stands) = stands else {
                return Ok(None);
            };
            let still_open = stands.still_open.map(|open| {
                Ok::<_, ConversationError>(StillOpen {
                    asked: asked_turn(open.asked)?,
                    marked: open.marked,
                    bare: open.bare,
                    needs_press: open.needs_press,
                })
            });
            Ok(Some(WorkInCopy {
                into: stands.into,
                can_add: stands.can_add,
                can_undo: stands.can_undo,
                still_open: still_open.transpose()?,
            }))
        })
    }

    fn change_work(
        &self,
        ask: AskForWork,
    ) -> EnvironmentFuture<'_, Result<WorkCarried, ConversationError>> {
        Box::pin(async move {
            let chat = ask.chat.to_string();
            let done = match ask.change {
                WorkChange::Add => {
                    let press = Press {
                        who: ask.initiator,
                        asked_in: ask.asked_in.to_string(),
                        over: ask.over,
                    };
                    self.0.add_work(&chat, &press).await
                }
                WorkChange::Undo => self.0.undo_work(&chat, &ask.initiator).await,
            };
            carried(&chat, done)
        })
    }

    fn asked_to_combine(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<AskedTurn>, ConversationError> {
        let asked = self.0.asked_to_combine(&chat.to_string());
        let asked = asked.map_err(|error| {
            tracing::warn!(%error, %chat, "who combines a chat's work can't be read");
            ConversationError::PlacementUnreadable
        })?;
        asked.map(asked_turn).transpose()
    }

    fn person_wrote(
        &self,
        chat: ConversationId,
        turn: AskedTurn,
    ) -> EnvironmentFuture<'_, Result<(), ConversationError>> {
        Box::pin(async move {
            let turn = Asked {
                asked_in: turn.asked_in.to_string(),
                turn: turn.turn,
            };
            let wrote = self.0.person_wrote(&chat.to_string(), &turn).await;
            wrote.map_err(|error| {
                tracing::warn!(%error, %chat, "that combined work waits for a press was not saved");
                ConversationError::Unavailable
            })
        })
    }

    fn add_combined(
        &self,
        chat: ConversationId,
        over: String,
    ) -> EnvironmentFuture<'_, Result<WorkOutcome, ConversationError>> {
        Box::pin(async move {
            let chat = chat.to_string();
            let done = self.0.add_combined(&chat, &over).await;
            Ok(match carried(&chat, done)? {
                WorkCarried::Is(outcome) => outcome,
                WorkCarried::Asks(_) => WorkOutcome::NothingNew,
            })
        })
    }

    fn databases(&self, chat: &ConversationId) -> Result<Option<ChatDatabases>, ConversationError> {
        let copy = self.0.of(&chat.to_string()).map_err(|error| {
            tracing::warn!(%error, %chat, "a chat's own copy can't be read");
            ConversationError::PlacementUnreadable
        })?;
        Ok(copy.as_ref().and_then(own_databases))
    }

    fn set_database_back(
        &self,
        ask: AskToSetBack,
    ) -> EnvironmentFuture<'_, Result<DatabaseOutcome, ConversationError>> {
        Box::pin(async move {
            let chat = ask.chat.to_string();
            let by = (ask.initiator.as_str(), ask.request.as_str());
            let done = self
                .0
                .set_back_database(&chat, &ask.path, ask.may_replace, by);
            set_back(&chat, done.await)
        })
    }

    fn set_back_before(
        &self,
        ask: &AskToSetBack,
    ) -> Result<Option<DatabaseOutcome>, ConversationError> {
        let chat = ask.chat.to_string();
        let before = self.0.set_back_before(&chat, &ask.path, &ask.request);
        match before.map_err(NotSetBack::from) {
            Ok(before) => before.map(|done| set_back(&chat, done)).transpose(),
            Err(why) => set_back(&chat, Err(why)).map(Some),
        }
    }

    fn setups(&self) -> Option<&dyn ChatSetups> {
        self.0.setups().map(|_| self as &dyn ChatSetups)
    }

    fn runs_with(&self, runner: Arc<dyn BackgroundRunner>) {
        if let Some(setups) = self.0.setups() {
            setups.bind_runner(Arc::new(SetupRunner(runner)));
        }
    }
}

fn set_back(
    chat: &str,
    done: Result<(), NotSetBack>,
) -> Result<DatabaseOutcome, ConversationError> {
    match done {
        Ok(()) => Ok(DatabaseOutcome::Done),
        Err(NotSetBack::NoCopy) => Ok(DatabaseOutcome::NoCopy),
        Err(NotSetBack::ThereNow) => Ok(DatabaseOutcome::ThereNow),
        Err(NotSetBack::SetupRuns) => Ok(DatabaseOutcome::BeingSetUp),
        Err(NotSetBack::Missing(why)) => Ok(DatabaseOutcome::Missing(why_missing(why))),
        Err(NotSetBack::Failed(error)) => {
            tracing::warn!(%error, chat, "a chat's database was not set back");
            Err(ConversationError::Unavailable)
        }
    }
}

fn own_databases(copy: &OwnCopy) -> Option<ChatDatabases> {
    let OwnDatabases { found, is_all } = copy.databases.clone()?;
    let seen = |database: OwnDatabase| {
        let source = Path::new(&database.path).strip_prefix(&copy.within);
        let source = source.ok().filter(|_| !database.is_on_a_server);
        ChatDatabase {
            is_on_a_server: database.is_on_a_server,
            source: source.and_then(Path::to_str).map(str::to_owned),
            missing: database.missing.map(why_missing),
            can_be_set_back: database.can_be_set_back(),
            set_back: database.set_back.map(|back| DatabaseSetBack {
                times: back.times,
                is_over: back.is_over,
            }),
            name_there: database.name_there,
            path: database.path,
        }
    };
    Some(ChatDatabases {
        items: found.into_iter().map(seen).collect(),
        is_all,
    })
}

fn why_missing(why: WhyMissing) -> MissingDatabase {
    match why {
        WhyMissing::InUse => MissingDatabase::InUse,
        WhyMissing::TooLarge => MissingDatabase::TooLarge,
        WhyMissing::TooSlow => MissingDatabase::TooSlow,
        WhyMissing::NoRoom => MissingDatabase::NoRoom,
        WhyMissing::NotIgnored => MissingDatabase::NotIgnored,
        WhyMissing::NotLookedFor => MissingDatabase::NotLookedFor,
        WhyMissing::Address => MissingDatabase::Address,
        WhyMissing::Failed => MissingDatabase::Failed,
        WhyMissing::ServerOff => MissingDatabase::ServerOff,
        WhyMissing::NotAllowed => MissingDatabase::NotAllowed,
        WhyMissing::NoProgram => MissingDatabase::NoProgram,
        WhyMissing::Shared => MissingDatabase::Shared,
    }
}

fn asked_turn(asked: Asked) -> Result<AskedTurn, ConversationError> {
    let asked_in = ConversationId::new(&asked.asked_in);
    Ok(AskedTurn {
        asked_in: asked_in.map_err(|_| ConversationError::PlacementUnreadable)?,
        turn: asked.turn,
    })
}

fn carried(chat: &str, done: Result<WorkDone, NotDone>) -> Result<WorkCarried, ConversationError> {
    Ok(WorkCarried::Is(match done {
        Ok(WorkDone::Done) => WorkOutcome::Done,
        Ok(WorkDone::NothingNew) => WorkOutcome::NothingNew,
        Ok(WorkDone::Combines(asks)) => {
            return Ok(WorkCarried::Asks(AsksToCombine {
                turn: asks.turn,
                work: asks.work,
                target: asks.target,
                into: asks.into,
                marked: asks.marked,
                bare: asks.bare,
            }))
        }
        Err(NotDone::NothingToUndo) => WorkOutcome::NothingToUndo,
        Err(NotDone::NoCopy) => WorkOutcome::NoWorktree,
        Err(NotDone::NotWhole(held)) => match held {
            HeldWork::OtherRepository => WorkOutcome::OtherRepository,
            HeldWork::GitAtWork => WorkOutcome::WorktreeUnfinished,
            HeldWork::NoCommit | HeldWork::NoBranch | HeldWork::NotWhole => {
                WorkOutcome::WorktreeUnreadable
            }
        },
        Err(NotDone::OnOtherBranch) => WorkOutcome::WorktreeOnOtherBranch,
        Err(NotDone::Conflict(files)) => WorkOutcome::Conflict(files),
        Err(NotDone::InTheWay(files)) => WorkOutcome::OpenEdits(files),
        Err(NotDone::TargetGone) => WorkOutcome::BranchGone,
        Err(NotDone::TargetElsewhere) => WorkOutcome::BranchInUse,
        Err(NotDone::SetupRuns) => WorkOutcome::BeingSetUp,
        Err(NotDone::TargetMoves) => WorkOutcome::BranchMoving,
        Err(NotDone::TargetAtWork) => WorkOutcome::ProjectUnfinished,
        Err(NotDone::Failed(error) | NotDone::Unrecorded(error)) => {
            tracing::warn!(%error, chat, "a chat's work was not carried through");
            return Err(ConversationError::Unavailable);
        }
    }))
}

fn unreadable(error: &AwayError, chat: &ConversationId) -> ConversationError {
    tracing::warn!(%error, %chat, "a chat's setup can't be read or changed");
    ConversationError::Unavailable
}

fn trouble(cause: SetupCause) -> SetupTrouble {
    match cause {
        SetupCause::ToolMissing => SetupTrouble::ToolMissing,
        SetupCause::LockFileOld => SetupTrouble::LockFileOld,
        SetupCause::NoNetwork => SetupTrouble::NoNetwork,
        SetupCause::DiskFull => SetupTrouble::DiskFull,
        SetupCause::TookTooLong => SetupTrouble::TookTooLong,
        SetupCause::NessaStopped => SetupTrouble::NessaStopped,
        SetupCause::Unknown => SetupTrouble::Unknown,
    }
}

fn seen(view: SetupView) -> ChatSetup {
    let setup = match view {
        SetupView::Asks(commands) => {
            return ChatSetup {
                commands,
                folder: None,
                is_closed: false,
                stands: Stands::Asks,
            }
        }
        SetupView::Stands(setup) => setup,
    };
    let stands = match setup.stands {
        SetupStands::Running { at } => Stands::Running { at },
        SetupStands::Done => Stands::Done,
        SetupStands::Failed(failure) => Stands::Failed {
            at: failure.at,
            trouble: trouble(failure.cause),
            said: failure.said,
        },
    };
    ChatSetup {
        commands: setup.commands,
        is_closed: setup.is_closed,
        folder: Some(setup.folder.to_string_lossy().into_owned()),
        stands,
    }
}

fn changed(
    result: Result<(), NotAnswered>,
    chat: &ConversationId,
) -> Result<SetupOutcome, ConversationError> {
    match result {
        Ok(()) => Ok(SetupOutcome::Done),
        Err(NotAnswered::NothingToAsk) => Ok(SetupOutcome::NothingToAsk),
        Err(NotAnswered::OtherCommands | NotAnswered::NotCommands) => {
            Ok(SetupOutcome::OtherCommands)
        }
        Err(NotAnswered::NotFailed) => Ok(SetupOutcome::NotFailed),
        Err(NotAnswered::TurnedOff) => Ok(SetupOutcome::TurnedOff),
        Err(NotAnswered::Failed(error)) => Err(unreadable(&error, chat)),
    }
}

impl ChatWorkingCopies {
    fn setup_of(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<(&Arc<Setups>, OwnCopy)>, ConversationError> {
        let copy = self.0.of(&chat.to_string());
        let copy = copy.map_err(|error| unreadable(&error, chat))?;
        Ok(self.0.setups().zip(copy))
    }
}

impl ChatSetups for ChatWorkingCopies {
    fn stands(&self, chat: &ConversationId) -> Result<Option<ChatSetup>, ConversationError> {
        let Some((setups, copy)) = self.setup_of(chat)? else {
            return Ok(None);
        };
        let view = setups.view(&copy);
        Ok(view.map_err(|error| unreadable(&error, chat))?.map(seen))
    }

    fn wait(
        &self,
        chat: ConversationId,
        longest: Duration,
    ) -> EnvironmentFuture<'_, Result<Option<ChatSetup>, ConversationError>> {
        Box::pin(async move {
            let Some((setups, copy)) = self.setup_of(&chat)? else {
                return Ok(None);
            };
            let stands = setups.wait(&copy.chat, longest).await;
            let stands = stands.map_err(|error| unreadable(&error, &chat))?;
            Ok(stands.map(|setup| seen(SetupView::Stands(setup))))
        })
    }

    fn answer(
        &self,
        ask: SetupAnswerAsk,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let Some((setups, copy)) = self.setup_of(&ask.chat)? else {
                return Ok(SetupOutcome::NothingToAsk);
            };
            let answered = setups.answer(&copy, &ask.commands, ask.allows, &ask.initiator);
            changed(answered.await, &ask.chat)
        })
    }

    fn try_again(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let Some((setups, copy)) = self.setup_of(&chat)? else {
                return Ok(SetupOutcome::NotFailed);
            };
            changed(setups.try_again(&copy, &initiator).await, &chat)
        })
    }

    fn close(
        &self,
        chat: ConversationId,
        initiator: String,
    ) -> EnvironmentFuture<'_, Result<SetupOutcome, ConversationError>> {
        Box::pin(async move {
            let Some((setups, copy)) = self.setup_of(&chat)? else {
                return Ok(SetupOutcome::NotFailed);
            };
            changed(setups.close(&copy.chat, &initiator).await, &chat)
        })
    }
}
