//! Which messages of a session are owed, and which can be forgotten.
//!
//! A later message can rule out retrying an earlier failure, and a usage limit
//! can hold back what waited behind it. Both are judged here, over one
//! fixed-size entry for each original message. [`Messages::release`] lets an
//! entry go once nothing can make it owed and it affects no other message, so a
//! session keeps what is live, what is owed, the newest message that moved on
//! for good, and what came after that one.

use crate::fate::{Contradiction, Fate, Owing, Sent, Step};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Entry<Id> {
    id: Id,
    first: u64,
    newest: u64,
    fate: Fate,
}

/// One owed message.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Owed<'a, Id> {
    /// The original message.
    pub id: &'a Id,
    /// The saved position of its newest turn.
    pub position: u64,
    /// What it needs.
    pub owing: Owing,
}

/// The messages of one session, in saved order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Messages<Id = String> {
    kept: Vec<Entry<Id>>,
    turns: u64,
    newest_message: Option<u64>,
}

impl<Id> Default for Messages<Id> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            turns: 0,
            newest_message: None,
        }
    }
}

impl<Id: PartialEq> Messages<Id> {
    /// A message was admitted. Ids are the caller's to keep unique: one already
    /// released is not recognized.
    ///
    /// # Errors
    /// `id` is already kept.
    pub fn admit(&mut self, id: Id, sent: Sent, saved: bool) -> Result<(), Contradiction> {
        if self.fate(&id).is_some() {
            return Err(Contradiction);
        }
        let position = self.next_turn();
        if sent != Sent::Immediate {
            self.newest_message = Some(position);
        }
        self.kept.push(Entry {
            id,
            first: position,
            newest: position,
            fate: Fate::new(sent, saved),
        });
        Ok(())
    }

    /// A step of the newest turn of `id`.
    ///
    /// # Errors
    /// `id` is not kept, or the step contradicts the ones before it.
    pub fn step(&mut self, id: &Id, step: Step, saved: bool) -> Result<(), Contradiction> {
        self.entry(id)?.fate.step(step, saved)
    }

    /// A new turn resumes `id`.
    ///
    /// # Errors
    /// `id` is not kept, or is not owed a turn.
    pub fn resume(&mut self, id: &Id, saved: bool) -> Result<(), Contradiction> {
        self.entry(id)?.fate.resume(saved)?;
        let position = self.next_turn();
        self.entry(id)?.newest = position;
        Ok(())
    }

    /// What became of `id`, if it is still kept.
    pub fn fate(&self, id: &Id) -> Option<&Fate> {
        self.kept
            .iter()
            .rev()
            .find(|entry| entry.id == *id)
            .map(|entry| &entry.fate)
    }

    /// How many messages are kept.
    pub fn kept(&self) -> usize {
        self.kept.len()
    }

    /// The owed messages, by the saved position of their newest turn. `live` is
    /// whether this process holds a message's newest turn.
    pub fn owed(&self, live: impl Fn(&Id) -> bool) -> Vec<Owed<'_, Id>> {
        let moved_on = self
            .kept
            .iter()
            .rev()
            .find(|entry| entry.fate.moved_on(live(&entry.id)));
        let mut owed: Vec<_> = self
            .kept
            .iter()
            .filter_map(|entry| {
                let overtaken = moved_on.is_some_and(|later| later.first > entry.newest)
                    || (entry.newest > entry.first && self.newest_message > Some(entry.newest));
                let owing = entry.fate.owing(overtaken, live(&entry.id))?;
                let behind_a_failure = owing
                    == Owing::Resume {
                        behind_a_failure: true,
                    };
                let held = moved_on
                    .is_some_and(|limit| limit.fate.hit_a_limit() && entry.newest > limit.first);
                (!(behind_a_failure && held)).then_some(Owed {
                    id: &entry.id,
                    position: entry.newest,
                    owing,
                })
            })
            .collect();
        owed.sort_by_key(|owed| owed.position);
        owed
    }

    /// Forget every message that can never be owed again and no longer affects
    /// another one. A message this process does not hold gets no further step
    /// unless it is owed or was declined, so nothing but `live` and the entry
    /// itself is asked.
    pub fn release(&mut self, live: impl Fn(&Id) -> bool) {
        let Some(past) = self
            .kept
            .iter()
            .rev()
            .find(|entry| {
                !live(&entry.id)
                    && entry.fate.moved_on(false)
                    && entry.fate.owing(false, false).is_none()
            })
            .map(|entry| entry.first)
        else {
            return;
        };
        self.kept.retain(|entry| {
            entry.newest >= past
                || live(&entry.id)
                || entry.fate.owing(true, false).is_some()
                || entry.fate.awaits_its_ending()
        });
    }

    fn next_turn(&mut self) -> u64 {
        let position = self.turns;
        self.turns += 1;
        position
    }

    fn entry(&mut self, id: &Id) -> Result<&mut Entry<Id>, Contradiction> {
        self.kept
            .iter_mut()
            .rev()
            .find(|entry| entry.id == *id)
            .ok_or(Contradiction)
    }
}
