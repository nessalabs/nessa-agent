//! The small views an agent shows in its chat, as the conversation keeps
//! them: the last body of each, and nothing about presses. A press is the
//! message it sends ([`UserMessage::pressing`]), saved with its turn, so
//! whether a view was answered is read from the turns and never stored
//! beside them.
//!
//! ```text
//! host accepts a view ──record_view──▶ SessionChange::View ──fold──▶ SessionSnapshot::views
//! message with a press ──admit_press──▶ SessionChange::InputAccepted
//! views + invocations ──standings──▶ open(version) | answered(version) | ended
//! ```
//!
//! [`UserMessage::pressing`]: nessa_agent_domain::agent_execution::prompts::UserMessage::pressing
use super::{SessionSnapshot, StorageError};
use crate::agent_execution::agents::saved_turns::over;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{ViewId, ViewPress, ViewVersion},
    sessions::{ViewRecord, ViewRefused, ViewStanding},
};
use std::{collections::HashMap, fmt};

/// Why a view was not recorded.
#[derive(Debug)]
pub enum ViewRecordError {
    /// The conversation is not loaded here.
    NotLoaded,
    /// The views held do not allow it.
    Refused(ViewRefused),
    /// Recorded here, not yet saved: the next save carries it.
    Storage(StorageError),
}

impl fmt::Display for ViewRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoaded => f.write_str("the conversation is not loaded"),
            Self::Refused(refused) => refused.fmt(f),
            Self::Storage(error) => write!(f, "the view was not saved: {error}"),
        }
    }
}

impl std::error::Error for ViewRecordError {}

/// Why a press was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewPressRefused;

impl fmt::Display for ViewPressRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the view is not open at the version that was pressed")
    }
}

impl std::error::Error for ViewPressRefused {}

impl SessionSnapshot {
    /// The view `id` names.
    pub fn view(&self, id: ViewId) -> Option<&ViewRecord> {
        self.views.iter().find(|record| record.view == id)
    }

    /// Where each view stands, from the turns its presses sent. A press holds
    /// its view until its message is over for good, by [`over`]: a turn that a
    /// restart cut off and that goes on in a successor is not over, and one
    /// that a later message overtook is. A resumed turn carries its press on
    /// and is not another one. Linear in the conversation's turns.
    ///
    /// [`over`]: crate::agent_execution::agents::saved_turns::over
    pub fn view_standings(&self) -> HashMap<ViewId, ViewStanding> {
        let mut presses: HashMap<ViewId, (u32, Option<&ExecutionId>)> = HashMap::new();
        let mut settled = None;
        for (index, press) in self.presses_at(|held| held.revision) {
            let (count, waiting) = presses.entry(press.view()).or_default();
            if settled.get_or_insert_with(|| over(self))[index] {
                *count = count.saturating_add(1);
            } else {
                *waiting = Some(&self.invocations[index].request.execution_id);
            }
        }
        self.views
            .iter()
            .map(|record| {
                let (over, waiting) = presses.get(&record.view).copied().unwrap_or_default();
                let version = ViewVersion::new(record.revision, over)
                    .expect("a held view's revision counts from 1");
                let standing = match waiting {
                    _ if record.ended => ViewStanding::Ended(version),
                    Some(turn) => ViewStanding::Answered(version, turn.clone()),
                    None => ViewStanding::Open(version),
                };
                (record.view, standing)
            })
            .collect()
    }

    /// The words each view shows in place of its agent's: those of the last
    /// press on what its agent last made of it, also once the agent ended it. A
    /// view that is not here shows its agent's own. Linear in the
    /// conversation's turns.
    pub fn view_words(&self) -> HashMap<ViewId, &str> {
        self.last_presses()
            .into_iter()
            .filter_map(|(view, press)| Some((view, press.words()?)))
            .collect()
    }

    /// The last press on what each view's agent last made of it, also once that
    /// press's turn is over or the agent ended the view. Linear in the
    /// conversation's turns.
    pub fn last_presses(&self) -> HashMap<ViewId, &ViewPress> {
        self.presses_at(ViewRecord::written_at)
            .map(|(_, press)| (press.view(), press))
            .collect()
    }

    fn presses_at(
        &self,
        revision: impl Fn(&ViewRecord) -> u32,
    ) -> impl Iterator<Item = (usize, &ViewPress)> {
        let turns = self.invocations.iter().enumerate();
        turns
            .filter(|(_, invocation)| invocation.resumed_from.is_none())
            .filter_map(move |(index, invocation)| {
                let press = invocation.request.user_message.press()?;
                let held = self.view(press.view())?;
                (revision(held) == press.version().revision()).then_some((index, press))
            })
    }

    /// Checks a press against the views and turns held: its view is open at
    /// the version pressed.
    ///
    /// # Errors
    /// [`ViewPressRefused`] when it is not.
    pub fn admit_press(&self, press: &ViewPress) -> Result<(), ViewPressRefused> {
        match self.view_standings().get(&press.view()) {
            Some(ViewStanding::Open(version)) if *version == press.version() => Ok(()),
            _ => Err(ViewPressRefused),
        }
    }
}

pub(super) fn corrupt(reason: &str) -> StorageError {
    StorageError::Corrupt(format!("view record: {reason}"))
}
