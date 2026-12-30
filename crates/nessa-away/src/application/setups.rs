use super::{
    aways::{now_ms, NESSA},
    locks::Locks,
    AwayAudit, RanTo, RunsCommands, SetupFiles, SetupRecords,
};
use crate::domain::{
    can_be_commands, cause_of, commands_for, files_that_say, AwayError, AwayEvent, OwnCopy, Setup,
    SetupAnswer, SetupCause, SetupFailure, SetupStands,
};
use nessa_timer::clock;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, PoisonError},
    time::Duration,
};
use tokio::sync::{watch, OwnedMutexGuard};

const HERE: &str = "here";
const NO_CHAT: &str = "every chat";
const MOST_OTHERS: usize = 8;
const MOST_KEPT_OF_WHAT_IT_SAID: usize = 4_096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupView {
    Asks(Vec<String>),
    Stands(Setup),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAnswered {
    NothingToAsk,
    OtherCommands,
    NotCommands,
    NotFailed,
    TurnedOff,
    Failed(AwayError),
}

impl From<AwayError> for NotAnswered {
    fn from(error: AwayError) -> Self {
        Self::Failed(error)
    }
}

struct Needs {
    folder: PathBuf,
    answered_for: PathBuf,
    commands: Vec<String>,
}

struct Running {
    stop: watch::Sender<bool>,
    ended: watch::Receiver<bool>,
}

pub struct Setups {
    records: Arc<dyn SetupRecords>,
    files: Arc<dyn SetupFiles>,
    audit: Arc<dyn AwayAudit>,
    runner: OnceLock<Arc<dyn RunsCommands>>,
    running: Mutex<HashMap<String, Running>>,
    answering: Locks,
}

impl Setups {
    pub fn new(
        records: Arc<dyn SetupRecords>,
        files: Arc<dyn SetupFiles>,
        audit: Arc<dyn AwayAudit>,
    ) -> Self {
        Self {
            records,
            files,
            audit,
            runner: OnceLock::new(),
            running: Mutex::default(),
            answering: Locks::default(),
        }
    }

    pub fn bind_runner(&self, runner: Arc<dyn RunsCommands>) {
        let _ = self.runner.set(runner);
    }

    fn running(&self) -> std::sync::MutexGuard<'_, HashMap<String, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn needs(&self, copy: &OwnCopy) -> Result<Needs, AwayError> {
        let root = || (copy.folder.clone(), copy.project.clone());
        let is_root = copy.within.as_os_str().is_empty();
        let (folder, answered_for) = match is_root {
            true => root(),
            false => (
                copy.folder.join(&copy.within),
                copy.project.join(&copy.within),
            ),
        };
        let commands = self.found_in(&folder)?;
        let is_own = || {
            let answer = self.records.answer(&answered_for)?;
            Ok::<_, AwayError>(answer.is_some_and(|answer| answer.is_own))
        };
        if is_root || !commands.is_empty() || is_own()? {
            return Ok(Needs {
                folder,
                answered_for,
                commands,
            });
        }
        let (folder, answered_for) = root();
        Ok(Needs {
            commands: self.found_in(&folder)?,
            folder,
            answered_for,
        })
    }

    fn found_in(&self, folder: &Path) -> Result<Vec<String>, AwayError> {
        let names: Vec<_> = files_that_say().collect();
        Ok(commands_for(&self.files.there(folder, &names)?))
    }

    pub async fn begin(self: &Arc<Self>, copy: &OwnCopy) -> Result<(), AwayError> {
        let lock = self.answering.of(&copy.chat);
        let _held = lock.lock().await;
        if self.records.read(&copy.chat)?.is_some() {
            return Ok(());
        }
        let cause = "the chat's worktree was made";
        match self.starts_if_allowed(copy, cause, &copy.made_by).await {
            Err(NotAnswered::Failed(error)) => Err(error),
            _ => Ok(()),
        }
    }

    pub async fn try_again(self: &Arc<Self>, copy: &OwnCopy, who: &str) -> Result<(), NotAnswered> {
        let lock = self.answering.of(&copy.chat);
        let _held = lock.lock().await;
        self.open_failure(&copy.chat).await?;
        self.clear(&copy.chat).await?;
        self.starts_if_allowed(copy, "it was tried again", who)
            .await
    }

    async fn starts_if_allowed(
        self: &Arc<Self>,
        copy: &OwnCopy,
        cause: &str,
        who: &str,
    ) -> Result<(), NotAnswered> {
        let needs = self.needs(copy)?;
        let lock = self.answering.of(&needs.answered_for.to_string_lossy());
        let _held = lock.lock().await;
        let answer = self.records.answer(&needs.answered_for)?;
        let setup = Setup {
            chat: copy.chat.clone(),
            folder: needs.folder,
            commands: allowed(answer.as_ref(), needs.commands)?,
            stands: SetupStands::Running { at: 0 },
            is_noted: false,
            is_closed: false,
        };
        Ok(self.starts(setup, cause, who).await?)
    }

    pub async fn close(&self, chat: &str, who: &str) -> Result<(), NotAnswered> {
        let lock = self.answering.of(chat);
        let _held = lock.lock().await;
        let setup = self.open_failure(chat).await?;
        self.clear(chat).await?;
        let stands = described(&setup.stands);
        let cause = "the person closed it";
        let action = "setup_closed";
        self.note(chat, action, (&stands, &stands), cause, None, who)?;
        let closed = self.records.save(&Setup {
            is_closed: true,
            ..setup
        });
        self.undone(chat, action, &stands, cause, &closed, who);
        Ok(closed?)
    }

    async fn open_failure(&self, chat: &str) -> Result<Setup, NotAnswered> {
        let is_ending = !matches!(
            self.records.read(chat)?.map(|setup| setup.stands),
            Some(SetupStands::Running { .. })
        );
        let ends = self.running().get(chat).map(|one| one.ended.clone());
        if let (Some(mut ended), true) = (ends, is_ending) {
            let _ = ended.wait_for(|ended| *ended).await;
        }
        self.settled(chat).await?;
        let is_open =
            |setup: &Setup| matches!(setup.stands, SetupStands::Failed(_)) && !setup.is_closed;
        let setup = self.stands(chat)?.filter(is_open);
        setup.ok_or(NotAnswered::NotFailed)
    }

    async fn clear(&self, chat: &str) -> Result<(), AwayError> {
        match self.runner.get() {
            Some(runner) => runner.clear(&self.records.mark(chat)).await,
            None => Ok(()),
        }
    }

    fn runner(&self) -> Result<Arc<dyn RunsCommands>, AwayError> {
        let runner = self.runner.get().cloned();
        runner.ok_or(AwayError::Record("nothing can run a command yet".into()))
    }

    fn undone(
        &self,
        chat: &str,
        action: &'static str,
        stays: &str,
        cause: &str,
        done: &Result<(), AwayError>,
        who: &str,
    ) {
        let Err(error) = done else { return };
        let failure = Some(error.to_string());
        if let Err(error) = self.note(chat, action, (stays, stays), cause, failure, who) {
            tracing::warn!(%error, chat, "what could not be kept is written down as done");
        }
    }

    async fn starts(
        self: &Arc<Self>,
        setup: Setup,
        cause: &str,
        who: &str,
    ) -> Result<(), AwayError> {
        let runner = self.runner()?;
        let before = self.records.read(&setup.chat)?;
        let before = before.map_or_else(|| "none".to_owned(), |setup| described(&setup.stands));
        let runs = format!("runs {}", setup.commands.join("; "));
        self.note(
            &setup.chat,
            "setup_began",
            (&before, &runs),
            cause,
            None,
            who,
        )?;
        let (stop, stopped) = watch::channel(false);
        let (ends, ended) = watch::channel(false);
        let running = Running { stop, ended };
        self.running().insert(setup.chat.clone(), running);
        let saved = self.records.save(&setup);
        if saved.is_err() {
            self.running().remove(&setup.chat);
            self.undone(&setup.chat, "setup_began", &before, cause, &saved, who);
            return saved;
        }
        let setups = self.clone();
        nessa_telemetry::spawn(async move {
            let chat = setup.chat.clone();
            setups.carry_out(setup, runner, stopped).await;
            setups.running().remove(&chat);
            ends.send_replace(true);
        });
        Ok(())
    }

    async fn carry_out(
        &self,
        mut setup: Setup,
        runner: Arc<dyn RunsCommands>,
        stopped: watch::Receiver<bool>,
    ) {
        let mut stands = SetupStands::Done;
        for (at, command) in setup.commands.clone().iter().enumerate() {
            setup.stands = SetupStands::Running { at };
            if let Err(error) = self.records.save(&setup) {
                tracing::warn!(%error, chat = setup.chat, "how far a setup is can't be kept");
            }
            let mark = self.records.mark(&setup.chat);
            let ran = runner
                .run(command, &setup.folder, &mark, stopped.clone())
                .await;
            let is_clear = ran.is_gone || runner.clear(&mark).await.is_ok();
            let cause = match ran.to {
                RanTo::GoodEnd if is_clear => None,
                RanTo::GoodEnd => Some(SetupCause::Unknown),
                RanTo::BadEnd(exit_code) => Some(cause_of(command, exit_code, &ran.said)),
                RanTo::TimeLimit => Some(SetupCause::TookTooLong),
                RanTo::NessaStop => Some(SetupCause::NessaStopped),
            };
            if let Some(cause) = cause {
                let said = the_end_of(&ran.said, MOST_KEPT_OF_WHAT_IT_SAID).to_owned();
                stands = SetupStands::Failed(SetupFailure { at, cause, said });
                break;
            }
        }
        let ended = Setup { stands, ..setup };
        if let Err(error) = self.records.save(&ended) {
            tracing::warn!(%error, chat = ended.chat, "how a setup ended can't be kept");
            return;
        }
        if let Err(error) = self.notes_end(ended) {
            tracing::warn!(%error, "how a setup ended is written down later");
        }
    }

    fn notes_end(&self, setup: Setup) -> Result<(), AwayError> {
        let (at, failure, cause) = match &setup.stands {
            SetupStands::Running { .. } => return Ok(()),
            SetupStands::Done => (setup.commands.len(), None, "its commands ended"),
            SetupStands::Failed(failure) => {
                let why = match failure.cause {
                    SetupCause::NessaStopped => "it was stopped, or its end was not kept",
                    _ => "a command failed",
                };
                (failure.at + 1, Some(format!("{:?}", failure.cause)), why)
            }
        };
        let before = format!("runs command {at}");
        let after = described(&setup.stands);
        let ended = (before.as_str(), after.as_str());
        self.note(&setup.chat, "setup_ended", ended, cause, failure, NESSA)?;
        self.records.save(&Setup {
            is_noted: true,
            ..setup
        })
    }

    pub async fn end(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.answering.of(chat);
        let _held = lock.lock().await;
        let running = self.running().get(chat).map(|running| {
            running.stop.send_replace(true);
            running.ended.clone()
        });
        if let Some(mut ended) = running {
            let _ = ended.wait_for(|ended| *ended).await;
        }
        self.clear(chat).await?;
        match self.records.read(chat) {
            Ok(_) => self.settled(chat).await?,
            Err(error) => {
                tracing::warn!(%error, chat, "a setup that can't be read goes with its folder");
            }
        }
        self.records.remove(chat)
    }

    pub async fn settle(&self, chat: &str) -> Result<(), AwayError> {
        let lock = self.answering.of(chat);
        let _held = lock.lock().await;
        if let Err(error) = self.records.read(chat) {
            tracing::warn!(%error, chat, "how far a setup is can't be read");
            return Ok(());
        }
        self.settled(chat).await
    }

    async fn settled(&self, chat: &str) -> Result<(), AwayError> {
        if let Some(kept) = self.kept_as_running(chat)? {
            self.clear(chat).await?;
            let setup = cut_off(kept);
            self.records.save(&setup)?;
            return self.notes_end(setup);
        }
        if self.running().contains_key(chat) {
            return Ok(());
        }
        match self.records.read(chat)? {
            Some(setup) if !setup.is_noted => self.notes_end(setup),
            _ => Ok(()),
        }
    }

    pub async fn at_rest(&self, chat: &str) -> Result<Option<OwnedMutexGuard<()>>, AwayError> {
        let held = self.answering.of(chat).lock_owned().await;
        if self.running().contains_key(chat) || self.clear(chat).await.is_err() {
            return Ok(None);
        }
        self.settled(chat).await?;
        Ok(Some(held))
    }

    fn kept_as_running(&self, chat: &str) -> Result<Option<Setup>, AwayError> {
        let is_running = |setup: &Setup| matches!(setup.stands, SetupStands::Running { .. });
        let kept = self.records.read(chat)?.filter(is_running);
        if kept.is_none() || self.running().contains_key(chat) {
            return Ok(None);
        }
        Ok(self.records.read(chat)?.filter(is_running))
    }

    pub fn stands(&self, chat: &str) -> Result<Option<Setup>, AwayError> {
        match self.kept_as_running(chat)? {
            Some(setup) => Ok(Some(cut_off(setup))),
            None => self.records.read(chat),
        }
    }

    pub fn view(&self, copy: &OwnCopy) -> Result<Option<SetupView>, AwayError> {
        let stands = self.stands(&copy.chat)?;
        if let Some(setup) = &stands {
            if setup.stands != SetupStands::Done && !setup.is_closed {
                return Ok(stands.map(SetupView::Stands));
            }
        }
        let needs = self.needs(copy)?;
        let answer = self.records.answer(&needs.answered_for)?;
        if asks(answer.as_ref(), &needs.commands) {
            return Ok(Some(SetupView::Asks(needs.commands)));
        }
        Ok(stands.map(SetupView::Stands))
    }

    pub async fn wait(&self, chat: &str, longest: Duration) -> Result<Option<Setup>, AwayError> {
        let ended = self
            .running()
            .get(chat)
            .map(|running| running.ended.clone());
        if let Some(mut ended) = ended {
            let _ = clock::timeout(longest, ended.wait_for(|ended| *ended)).await;
        }
        self.stands(chat)
    }

    pub async fn answer(
        &self,
        copy: &OwnCopy,
        commands: &[String],
        is_on: bool,
        who: &str,
    ) -> Result<(), NotAnswered> {
        let needs = self.needs(copy)?;
        if needs.commands.is_empty() {
            return Err(NotAnswered::NothingToAsk);
        }
        if needs.commands != commands {
            return Err(NotAnswered::OtherCommands);
        }
        let lock = self.answering.of(&needs.answered_for.to_string_lossy());
        let _held = lock.lock().await;
        let kept = self.records.answer(&needs.answered_for)?;
        let is_same =
            |kept: &SetupAnswer| kept.is_on == is_on && !kept.is_own && kept.commands == commands;
        if kept.as_ref().is_some_and(is_same) {
            return Ok(());
        }
        if !asks(kept.as_ref(), commands) {
            return Err(NotAnswered::NothingToAsk);
        }
        let answer = SetupAnswer {
            folder: needs.answered_for,
            commands: needs.commands,
            others: kept.map(older).unwrap_or_default(),
            is_on,
            is_own: false,
        };
        Ok(self.keep(&copy.chat, answer, who)?)
    }

    pub async fn set(
        &self,
        folder: &Path,
        commands: Vec<String>,
        is_on: bool,
        who: &str,
    ) -> Result<SetupAnswer, NotAnswered> {
        let lock = self.answering.of(&folder.to_string_lossy());
        let _held = lock.lock().await;
        let was = self.records.answer(folder)?;
        let was = was.ok_or(NotAnswered::NothingToAsk)?;
        if !can_be_commands(&commands) {
            return Err(NotAnswered::NotCommands);
        }
        let answer = SetupAnswer {
            is_own: was.is_own || was.commands != commands,
            commands,
            is_on,
            ..was
        };
        self.keep(NO_CHAT, answer.clone(), who)?;
        Ok(answer)
    }

    pub fn answers(&self) -> Result<Vec<SetupAnswer>, AwayError> {
        let (mut answers, unreadable) = self.records.answers()?;
        for file in &unreadable {
            tracing::error!(file, "how a repository is set up can't be read");
        }
        answers.sort_by(|one, other| one.folder.cmp(&other.folder));
        Ok(answers)
    }

    fn keep(&self, chat: &str, answer: SetupAnswer, who: &str) -> Result<(), AwayError> {
        let was = self.records.answer(&answer.folder)?;
        if was.as_ref() == Some(&answer) {
            return Ok(());
        }
        let before = was.as_ref().map_or_else(|| "none".to_owned(), said);
        let after = said(&answer);
        let cause = answer.folder.display().to_string();
        let changed = (before.as_str(), after.as_str());
        self.note(chat, "setup_answered", changed, &cause, None, who)?;
        self.records.save_answer(&answer).inspect_err(|error| {
            let now = match self.records.answer(&answer.folder) {
                Ok(now) => now.as_ref().map_or_else(|| "none".to_owned(), said),
                Err(_) => "can't be read".to_owned(),
            };
            let failure = Some(error.to_string());
            let stays = (before.as_str(), now.as_str());
            if let Err(error) = self.note(chat, "setup_answered", stays, &cause, failure, who) {
                tracing::warn!(%error, "an answer that could not be saved is written down as given");
            }
        })
    }

    fn note(
        &self,
        chat: &str,
        action: &'static str,
        (before, after): (&str, &str),
        cause: &str,
        failure: Option<String>,
        who: &str,
    ) -> Result<(), AwayError> {
        self.audit.record(&AwayEvent {
            at_ms: now_ms(),
            thread: chat.to_owned(),
            machine: HERE.into(),
            action: action.into(),
            before: before.to_owned(),
            after: after.to_owned(),
            cause: cause.to_owned(),
            failure: failure.map(Into::into),
            initiator: who.to_owned(),
        })
    }
}

fn cut_off(setup: Setup) -> Setup {
    let at = match setup.stands {
        SetupStands::Running { at } => at,
        SetupStands::Done | SetupStands::Failed(_) => return setup,
    };
    Setup {
        stands: SetupStands::Failed(SetupFailure {
            at,
            cause: SetupCause::NessaStopped,
            said: String::new(),
        }),
        ..setup
    }
}

fn older(kept: SetupAnswer) -> Vec<Vec<String>> {
    let mut others = vec![kept.commands];
    others.extend(kept.others);
    others.truncate(MOST_OTHERS);
    others
}

fn names(answer: &SetupAnswer, needs: &[String]) -> bool {
    answer.commands == needs || answer.others.iter().any(|other| other == needs)
}

fn allowed(answer: Option<&SetupAnswer>, needs: Vec<String>) -> Result<Vec<String>, NotAnswered> {
    match answer {
        Some(answer) if !answer.is_on => Err(NotAnswered::TurnedOff),
        Some(answer) if answer.is_own => Ok(answer.commands.clone()),
        Some(answer) if !needs.is_empty() && names(answer, &needs) => Ok(needs),
        _ => Err(NotAnswered::OtherCommands),
    }
}

fn asks(answer: Option<&SetupAnswer>, needs: &[String]) -> bool {
    let is_settled =
        answer.is_some_and(|answer| !answer.is_on || answer.is_own || names(answer, needs));
    !needs.is_empty() && !is_settled
}

fn said(answer: &SetupAnswer) -> String {
    let is_on = if answer.is_on { "allowed" } else { "refused" };
    let mut said = format!("{is_on}: {}", answer.commands.join("; "));
    for other in &answer.others {
        said += &format!(", before that: {}", other.join("; "));
    }
    said
}

fn described(stands: &SetupStands) -> String {
    match stands {
        SetupStands::Running { at } => format!("runs command {}", at + 1),
        SetupStands::Done => "done".to_owned(),
        SetupStands::Failed(failure) => format!("failed at command {}", failure.at + 1),
    }
}

fn the_end_of(said: &str, most: usize) -> &str {
    let from = said.len().saturating_sub(most);
    let from = (from..=said.len()).find(|at| said.is_char_boundary(*at));
    said[from.unwrap_or(said.len())..].trim()
}
