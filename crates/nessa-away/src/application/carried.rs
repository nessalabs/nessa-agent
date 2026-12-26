use super::{
    aways::{Ask, Aways, Place, TRIES},
    steps::Hand,
    AskForSignIn, AsksFor,
};
use crate::domain::{AwayError, AwayMachine, Placed};
use nessa_away_core::{Machine, Site, Step, Work};
use nessa_timer::clock;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThereFor {
    pub key: String,
    pub branch: String,
    pub folder: String,
}

impl Aways {
    pub async fn place_chat(&self, ask: Ask) -> Result<Placed, AwayError> {
        if let Place::Machine(machine) = &ask.place {
            self.points_at(&ask, machine).await?;
        }
        self.admit(ask).await
    }

    async fn points_at(&self, ask: &Ask, machine: &str) -> Result<(), AwayError> {
        let lock = self.lock_of(&ask.thread);
        let _held = lock.lock().await;
        let Some(mut record) = self.records.read(&ask.thread)? else {
            return Ok(());
        };
        if record.site != Site::Ready || record.machine.id == machine {
            return Ok(());
        }
        if record.away.work() != Work::Home || record.away.machine() != Machine::Theirs {
            return Err(AwayError::Refused(
                "the files of this chat are on another machine".into(),
            ));
        }
        self.sign_ins
            .is_there(&AskForSignIn {
                asks_for: AsksFor::Place,
                thread: ask.thread.clone(),
                machine: Some(machine.to_owned()),
                made_for_it: false,
                agent: ask.agent.clone(),
                who: ask.who.clone(),
            })
            .await?;
        let before = record.clone();
        record.machine = AwayMachine {
            id: machine.to_owned(),
            made: false,
        };
        record.far = None;
        self.records.save(&record)?;
        let cause = "the chat moves there";
        self.note(
            Some(&before),
            &record,
            "machine_chosen",
            cause,
            None,
            &ask.who,
        )
    }

    pub async fn files_there(&self, chat: &str, who: &str) -> Result<ThereFor, AwayError> {
        let lock = self.lock_of(chat);
        let _held = lock.lock().await;
        let record = self.records.read(chat)?.ok_or(AwayError::NotPlaced)?;
        record.placed()?;
        let mut hand = Hand::new(record, who);
        let mut tries = 0;
        while hand.record.away.work() != Work::There {
            if hand.record.away.work() == Work::Returning {
                return Err(AwayError::Files("they are on their way back".into()));
            }
            match self.perform(&mut hand, Step::SendFiles).await {
                Ok(_) => tries = 0,
                Err(AwayError::Lost(_)) if tries < TRIES => {
                    tries += 1;
                    clock::sleep(self.settings.try_again).await;
                }
                Err(error) => return Err(error),
            }
        }
        let home = self.reach(&mut hand).await?.home().await?;
        let root = hand.record.far_root();
        let folder = Path::new(&home).join(&root).join(&hand.record.within);
        Ok(ThereFor {
            key: root.replace('/', "-"),
            branch: hand.record.branch.clone(),
            folder: folder.display().to_string(),
        })
    }

    pub fn take_notices(&self, chat: &str) -> Result<Vec<String>, AwayError> {
        let Some(mut record) = self.records.read(chat)? else {
            return Ok(Vec::new());
        };
        let notices = std::mem::take(&mut record.notices);
        if !notices.is_empty() {
            self.records.save(&record)?;
        }
        Ok(notices)
    }
}
