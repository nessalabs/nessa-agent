use super::{
    aways::{now_ms, Aways},
    AskForSignIn, AsksFor, FarMachine, MoveFailure, SignIn, Told,
};
use crate::domain::{AwayError, AwayMachine, AwayRecord};
use nessa_agent_domain::agent_execution::{
    executions::MessageChunk,
    tools::{ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus},
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_away_core::{Event, Machine, Stands, Step, Work};
use std::sync::Arc;

const GONE: &str =
    "The other machine is gone, and with it what was changed there since the files last came home.";
const TROUBLE: usize = 500;

pub(super) struct Hand {
    pub record: AwayRecord,
    pub reached: Option<Arc<dyn FarMachine>>,
    pub sign_in: SignIn,
    pub who: String,
}

impl Hand {
    pub fn new(record: AwayRecord, who: &str) -> Self {
        Self {
            record,
            reached: None,
            sign_in: SignIn::ItsOwn,
            who: who.to_owned(),
        }
    }

    pub fn asks_for(&self, agent: &str) -> AskForSignIn {
        let machine = self.record.away.machine();
        AskForSignIn {
            asks_for: AsksFor::Message,
            thread: self.record.thread.clone(),
            machine: (machine != Machine::NotHeld).then(|| self.record.machine.id.clone()),
            made_for_it: machine != Machine::Theirs,
            agent: agent.to_owned(),
            who: self.who.clone(),
        }
    }
}

impl Aways {
    pub(super) async fn stands(&self, hand: &Hand) -> Result<Stands, AwayError> {
        let machine = &hand.record.machine;
        let was_there = match hand.record.away.machine() {
            Machine::NotHeld => return Ok(Stands::Gone),
            Machine::Theirs => true,
            Machine::Held => machine.made,
        };
        let stands = self.machines.stands(&machine.id).await?;
        Ok(stands.unwrap_or(if was_there {
            Stands::Gone
        } else {
            Stands::Rests
        }))
    }

    pub(super) async fn reach(&self, hand: &mut Hand) -> Result<Arc<dyn FarMachine>, AwayError> {
        if let Some(reached) = &hand.reached {
            return Ok(reached.clone());
        }
        let id = hand.record.machine.id.clone();
        if hand.record.away.machine() == Machine::Held && !hand.record.machine.made {
            let name = format!("Thread {}", hand.record.branch.replace("nessa/", ""));
            let made = self.machines.make(&id, &name, &hand.who).await;
            if !matches!(made, Ok(()) | Err(AwayError::MachineGone)) {
                return Err(made.err().unwrap_or(AwayError::MachineGone));
            }
            let before = hand.record.clone();
            hand.record.machine.made = true;
            let (action, cause) = match &made {
                Ok(()) => ("machine_made", "asked"),
                Err(_) => ("machine_lost", "it was removed before it was ready"),
            };
            self.saved(hand, &before, action, cause)?;
            made?;
        }
        let reached = self.machines.reach(&id, &hand.who).await?;
        hand.reached = Some(reached.clone());
        Ok(reached)
    }

    fn saved(
        &self,
        hand: &Hand,
        before: &AwayRecord,
        action: &'static str,
        cause: &str,
    ) -> Result<(), AwayError> {
        self.records.save(&hand.record)?;
        self.note(Some(before), &hand.record, action, cause, None, &hand.who)
    }

    fn happens(
        &self,
        hand: &mut Hand,
        event: Event,
        action: &'static str,
        cause: &str,
    ) -> Result<(), AwayError> {
        self.happens_and_tells(hand, event, action, cause, Vec::new())
    }

    fn happens_and_tells(
        &self,
        hand: &mut Hand,
        event: Event,
        action: &'static str,
        cause: &str,
        told: Vec<String>,
    ) -> Result<(), AwayError> {
        let before = hand.record.clone();
        hand.record.away = before
            .away
            .after(event)
            .map_err(|_| AwayError::Record(format!("{action} can't follow {before:?}")))?;
        if hand.record.away.work() == Work::Home {
            hand.record.trouble = None;
            hand.record.failures = 0;
            hand.record.waits_until_ms = 0;
        }
        let cause = told
            .iter()
            .fold(cause.to_owned(), |cause, told| format!("{cause}. {told}"));
        hand.record.will_say(told);
        self.saved(hand, &before, action, &cause)
    }

    pub(super) async fn perform(
        &self,
        hand: &mut Hand,
        step: Step,
    ) -> Result<Vec<String>, AwayError> {
        let done = self.performed(hand, step).await;
        if let Err(error) = &done {
            hand.reached = None;
            self.troubled(hand, step, error);
        }
        done
    }

    fn troubled(&self, hand: &mut Hand, step: Step, error: &AwayError) {
        let trouble: String = format!("{step:?}: {error}").chars().take(TROUBLE).collect();
        if hand.record.trouble.as_ref() == Some(&trouble) {
            return;
        }
        hand.record.trouble = Some(trouble);
        let noted = self.records.save(&hand.record).and_then(|()| {
            self.note(
                Some(&hand.record),
                &hand.record,
                action_of(step),
                &error.to_string(),
                Some(error.word()),
                &hand.who,
            )
        });
        if let Err(noted) = noted {
            tracing::warn!(%noted, %error, thread = hand.record.thread, "a failed step was not recorded");
        }
    }

    async fn performed(&self, hand: &mut Hand, step: Step) -> Result<Vec<String>, AwayError> {
        match step {
            Step::TakeMachine => self.take(hand).await?,
            Step::SendFiles => return self.send(hand).await,
            Step::BringFiles => return self.bring(hand).await,
            Step::GiveUpFiles => {
                self.reopen(hand, "the machine is gone", Some(GONE)).await?;
            }
            Step::StopMachine => {
                if self
                    .machines
                    .stop(&hand.record.machine.id, &hand.who)
                    .await?
                {
                    let cause = match hand.record.waits_until_ms {
                        0 => "idle",
                        _ => "it rests until the next try",
                    };
                    self.note(
                        Some(&hand.record),
                        &hand.record,
                        "machine_stopped",
                        cause,
                        None,
                        &hand.who,
                    )?;
                } else if hand.record.away.work() == Work::Home {
                    self.delete(hand, "it was never ready").await?;
                } else {
                    return Err(AwayError::Machine("it can't be stopped".into()));
                }
            }
            Step::DeleteMachine => {
                self.delete(hand, "the thread is done").await?;
            }
            Step::LetGo => {
                self.gone(hand).await?;
                hand.record.far = None;
                self.happens(hand, Event::LetGo, "machine_let_go", "it is gone")?;
            }
            Step::MachineIsGone => return Err(AwayError::MachineGone),
            Step::RunTurn | Step::Rest => {}
        }
        Ok(Vec::new())
    }

    pub(super) async fn reopen(
        &self,
        hand: &mut Hand,
        cause: &str,
        lost: Option<&str>,
    ) -> Result<(), AwayError> {
        let was = hand.record.away.work();
        let opened = self
            .files
            .open_again(&hand.record.move_key(), was, &hand.record.folder)
            .await?;
        hand.record.running = None;
        hand.record.far = None;
        let mut told = opened.told;
        if let Some(lost) = lost.filter(|_| was != Work::Going && !opened.came_home) {
            told.insert(0, lost.into());
        }
        self.happens_and_tells(hand, Event::GaveUp, "files_given_up", cause, told)
    }

    pub(super) async fn leave_there(&self, hand: &mut Hand, why: &str) -> Result<(), AwayError> {
        let far = self.reach(hand).await?;
        let folder = far.folder(&hand.record.far_root()).await?;
        let kept = self
            .files
            .give_up_home(
                &hand.record.move_key(),
                folder.as_ref(),
                &hand.record.folder,
            )
            .await?;
        let told = kept.map(|at| format!("What was changed is kept in {}", at.display()));
        let told = told.into_iter().collect();
        self.happens_and_tells(hand, Event::StaysThere, "files_stay_there", why, told)
    }

    async fn gone(&self, hand: &Hand) -> Result<(), AwayError> {
        let id = &hand.record.machine.id;
        if self.machines.delete(id, &hand.who).await? {
            return Ok(());
        }
        Err(AwayError::Machine("its removal isn't finished".into()))
    }

    async fn delete(&self, hand: &mut Hand, cause: &str) -> Result<(), AwayError> {
        self.gone(hand).await?;
        let before = hand.record.clone();
        hand.record.machine.made = true;
        self.saved(hand, &before, "machine_deleted", cause)
    }

    async fn take(&self, hand: &mut Hand) -> Result<(), AwayError> {
        let _slot = self.slot().await;
        self.room()?;
        self.machines.can_make().await?;
        hand.reached = None;
        hand.record.far = None;
        hand.record.machine = AwayMachine {
            id: uuid::Uuid::new_v4().to_string(),
            made: false,
        };
        self.happens(hand, Event::TookMachine, "machine_taken", "a new turn")
    }

    async fn send(&self, hand: &mut Hand) -> Result<Vec<String>, AwayError> {
        match self.send_to_its_folder(hand).await? {
            Ok(stayed) => Ok(stayed),
            Err(why) => {
                hand.record.far_folder = hand.record.far_folder.saturating_add(1);
                hand.record.far = None;
                self.happens(hand, Event::GaveUp, "files_go_elsewhere", &why)?;
                self.send_to_its_folder(hand)
                    .await?
                    .map_err(AwayError::Files)
            }
        }
    }

    async fn send_to_its_folder(
        &self,
        hand: &mut Hand,
    ) -> Result<Result<Vec<String>, String>, AwayError> {
        let far = self.reach(hand).await?;
        let folder = far.folder(&hand.record.far_root()).await?;
        if hand.record.away.work() == Work::Home {
            self.happens(hand, Event::Leaves, "files_leave", "a turn")?;
        }
        let key = hand.record.move_key();
        let home = hand.record.folder.clone();
        match self.files.carry_out(&key, &home, folder.as_ref()).await {
            Ok(stayed) => {
                hand.record.arrived = hand.record.away.trips();
                self.happens(hand, Event::Arrived, "files_arrived", "carried")?;
                Ok(Ok(stayed))
            }
            Err(MoveFailure::Occupied(why)) => {
                self.files.give_up_out(&key, &home, folder.as_ref()).await?;
                Ok(Err(format!("{} there: {why}", hand.record.far_root())))
            }
            Err(MoveFailure::AskAgain(why)) => Err(AwayError::Lost(why)),
            Err(MoveFailure::Stuck(why)) => Err(AwayError::Files(why)),
            Err(MoveFailure::GiveUp(why)) => {
                self.files.give_up_out(&key, &home, folder.as_ref()).await?;
                self.happens(hand, Event::GaveUp, "files_stay", &why)?;
                Err(AwayError::Files(why))
            }
        }
    }

    async fn bring(&self, hand: &mut Hand) -> Result<Vec<String>, AwayError> {
        if hand.record.away.work() == Work::There {
            self.settled_there(hand).await?;
            self.happens(hand, Event::TurnsBack, "files_return", "the turn ended")?;
        }
        let far = self.reach(hand).await?;
        let folder = far.folder(&hand.record.far_root()).await?;
        let key = hand.record.move_key();
        let home = hand.record.folder.clone();
        let arrived = hand.record.arrived_by();
        let carried = self
            .files
            .carry_home(&key, &arrived, folder.as_ref(), &home);
        match carried.await {
            Ok(told) => {
                hand.record.used_at_ms = now_ms();
                self.happens_and_tells(hand, Event::CameHome, "files_home", "carried", told)?;
                Ok(Vec::new())
            }
            Err(MoveFailure::AskAgain(why)) => Err(AwayError::Lost(why)),
            Err(MoveFailure::Stuck(why) | MoveFailure::Occupied(why)) => Err(AwayError::Files(why)),
            Err(MoveFailure::GiveUp(why)) => {
                self.leave_there(hand, &why).await?;
                Err(AwayError::Files(why))
            }
        }
    }
}

fn action_of(step: Step) -> &'static str {
    match step {
        Step::TakeMachine => "take_machine",
        Step::SendFiles => "send_files",
        Step::RunTurn => "run_turn",
        Step::BringFiles => "bring_files",
        Step::GiveUpFiles => "give_up_files",
        Step::StopMachine => "stop_machine",
        Step::DeleteMachine => "delete_machine",
        Step::LetGo => "let_go",
        Step::MachineIsGone => "machine_is_gone",
        Step::Rest => "rest",
    }
}

pub(super) struct Steps<'a> {
    told: &'a dyn Told,
    execution: &'a str,
    begun: Vec<Step>,
}

impl<'a> Steps<'a> {
    pub fn new(told: &'a dyn Told, execution: &'a str) -> Self {
        Self {
            told,
            execution,
            begun: Vec::new(),
        }
    }

    fn sending(&self, status: ToolStatus, detail: Option<String>) {
        let Ok(id) = ToolCallId::new(format!("away-send-{}", self.execution)) else {
            return;
        };
        self.told.tell(ExecutionUpdate::Tool(ToolCallUpdate::new(
            id,
            Some("Taking the files to the other machine".into()),
            Some(ToolKind::Move),
            Some(status),
            None,
            detail.map(|detail| vec![ToolContent::text(detail)]),
        )));
    }

    pub fn begin(&mut self, step: Step) {
        let step = match step {
            Step::TakeMachine => Step::SendFiles,
            step => step,
        };
        if self.begun.contains(&step) {
            return;
        }
        self.begun.push(step);
        match step {
            Step::SendFiles => self.sending(ToolStatus::Running, None),
            Step::BringFiles => self
                .told
                .tell(ExecutionUpdate::Message(MessageChunk::thought(
                    "Bringing the files back from the other machine.",
                ))),
            _ => {}
        }
    }

    pub fn done(&self, step: Step, said: Vec<String>) {
        if step == Step::SendFiles {
            let stayed =
                (!said.is_empty()).then(|| format!("Stayed on this machine: {}", said.join(", ")));
            self.sending(ToolStatus::Completed, stayed);
        }
    }

    pub fn failed(&self, step: Step, error: &AwayError) {
        if matches!(step, Step::TakeMachine | Step::SendFiles) {
            self.sending(ToolStatus::Failed, Some(error.to_string()));
        }
    }

    pub fn adds(&self, text: &str) {
        let text = MessageChunk::text(format!("\n\n{text}"));
        self.told.tell(ExecutionUpdate::Message(text));
    }

    pub fn still_there(&self, error: &AwayError) {
        self.adds(&format!(
            "The files of this turn are still on the other machine: {error}. Nessa keeps trying to bring them back."
        ));
    }
}
