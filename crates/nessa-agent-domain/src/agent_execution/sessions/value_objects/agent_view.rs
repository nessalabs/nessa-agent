//! The small views an agent shows in its chat, and the rules by which it
//! shows, changes and ends them.
//!
//! ```text
//! views held + ViewIntent ──next_view──▶ ViewRecord ──hold_view──▶ views held
//! ```
use crate::agent_execution::{
    executions::ExecutionId,
    prompts::{ViewId, ViewVersion},
};
use std::{
    collections::{HashMap, HashSet},
    fmt,
};

/// What a view shows, as the host encoded it: at most [`Self::MAX_BYTES`].
/// What it means is the host's to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewBody(Box<str>);

impl ViewBody {
    /// Most bytes a view's encoded body takes.
    pub const MAX_BYTES: usize = 6_144;

    /// Own `encoded` when it says something within [`Self::MAX_BYTES`].
    ///
    /// # Errors
    /// [`ViewValueError`] when it is empty or past the bound.
    pub fn new(encoded: impl Into<String>) -> Result<Self, ViewValueError> {
        let encoded = encoded.into();
        if encoded.is_empty() || encoded.len() > Self::MAX_BYTES {
            return Err(ViewValueError);
        }
        Ok(Self(encoded.into_boxed_str()))
    }

    /// The body as encoded.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A body that is empty or past [`ViewBody::MAX_BYTES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewValueError;

impl fmt::Display for ViewValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a view's body is not empty and within its bound")
    }
}

impl std::error::Error for ViewValueError {}

/// One view, as its agent last left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewRecord {
    /// The view's identity, kept through every change.
    pub view: ViewId,
    /// The turn whose agent first showed it. The view stays with that turn.
    pub turn: ExecutionId,
    /// The turn whose agent last changed it: [`Self::turn`] until one does.
    pub changed_by: ExecutionId,
    /// How many times the agent showed, changed or ended it, this one
    /// included.
    pub revision: u32,
    /// What it shows.
    pub body: ViewBody,
    /// Whether the agent ended it. An ended view never opens again.
    pub ended: bool,
}

impl ViewRecord {
    /// Most views one turn shows.
    pub const MAX_PER_TURN: usize = 4;

    /// The revision that wrote what it shows. Ending a view keeps its body.
    pub fn written_at(&self) -> u32 {
        self.revision - u32::from(self.ended)
    }
}

/// Where a view stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewStanding {
    /// A press on this version is taken.
    Open(ViewVersion),
    /// This version was pressed, and the turn that press sent is not over.
    Answered(ViewVersion, ExecutionId),
    /// Its agent ended it.
    Ended(ViewVersion),
}

impl ViewStanding {
    /// The version the view is at.
    pub fn version(&self) -> ViewVersion {
        match self {
            Self::Open(version) | Self::Answered(version, _) | Self::Ended(version) => *version,
        }
    }
}

/// What the agent asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewIntent {
    /// Show a new view under `view`.
    Show {
        /// The identity the host made for the call. The same call again
        /// names the same view.
        view: ViewId,
        /// What it shows.
        body: ViewBody,
    },
    /// Show something else in a view already there.
    Change {
        /// The view.
        view: ViewId,
        /// The revision the agent last got back.
        if_revision: u32,
        /// What it shows now.
        body: ViewBody,
    },
    /// End a view, which keeps its last body.
    End {
        /// The view.
        view: ViewId,
        /// The revision the agent last got back.
        if_revision: u32,
    },
}

/// Why an agent's change to a view was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewRefused {
    /// The turn is not one the conversation accepted.
    UnknownTurn,
    /// The turn already shows [`ViewRecord::MAX_PER_TURN`] views.
    Full,
    /// The conversation holds no such view.
    UnknownView,
    /// The view is at another revision, this one.
    Changed(u32),
    /// The view has ended.
    Ended,
}

impl fmt::Display for ViewRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTurn => {
                f.write_str("the view names a turn the conversation does not hold")
            }
            Self::Full => f.write_str("the turn shows as many views as one may"),
            Self::UnknownView => f.write_str("the conversation holds no such view"),
            Self::Changed(revision) => write!(f, "the view is at revision {revision}"),
            Self::Ended => f.write_str("the view has ended"),
        }
    }
}

impl std::error::Error for ViewRefused {}

/// What carrying out an intent comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewStep {
    /// This record is new.
    New(ViewRecord),
    /// The same intent was carried out before and left this record.
    Already(ViewRecord),
}

fn held(views: &[ViewRecord], id: ViewId) -> Option<&ViewRecord> {
    views.iter().find(|record| record.view == id)
}

fn of_turn(views: &[ViewRecord], turn: &ExecutionId) -> usize {
    views.iter().filter(|record| &record.turn == turn).count()
}

/// Carries out `intent` for `turn` on the `views` held. The same intent asked
/// again answers what it left, for as long as nothing changed the view since.
///
/// # Errors
/// [`ViewRefused`] when the views held do not allow it.
pub fn next_view(
    views: &[ViewRecord],
    holds: impl FnOnce(&ExecutionId) -> bool,
    turn: ExecutionId,
    intent: ViewIntent,
) -> Result<ViewStep, ViewRefused> {
    if !holds(&turn) {
        return Err(ViewRefused::UnknownTurn);
    }
    let (view, if_revision, body) = match intent {
        ViewIntent::Show { view, body } => {
            if let Some(shown) = held(views, view) {
                return Ok(ViewStep::Already(shown.clone()));
            }
            if of_turn(views, &turn) >= ViewRecord::MAX_PER_TURN {
                return Err(ViewRefused::Full);
            }
            return Ok(ViewStep::New(ViewRecord {
                view,
                changed_by: turn.clone(),
                turn,
                revision: 1,
                body,
                ended: false,
            }));
        }
        ViewIntent::Change {
            view,
            if_revision,
            body,
        } => (view, if_revision, Some(body)),
        ViewIntent::End { view, if_revision } => (view, if_revision, None),
    };
    let held = held(views, view).ok_or(ViewRefused::UnknownView)?;
    let next = ViewRecord {
        view,
        turn: held.turn.clone(),
        changed_by: turn,
        revision: if_revision.saturating_add(1),
        ended: body.is_none(),
        body: body.unwrap_or_else(|| held.body.clone()),
    };
    if *held == next {
        return Ok(ViewStep::Already(next));
    }
    if held.ended {
        return Err(ViewRefused::Ended);
    }
    if held.revision != if_revision {
        return Err(ViewRefused::Changed(held.revision));
    }
    Ok(ViewStep::New(next))
}

/// Checks a saved view against the `views` it follows: its turns are held, and
/// it is a new view or the next revision of one that has not ended.
///
/// # Errors
/// What is wrong with it.
pub fn check_view(
    views: &[ViewRecord],
    holds: impl Fn(&ExecutionId) -> bool,
    record: &ViewRecord,
) -> Result<(), &'static str> {
    if !holds(&record.turn) || !holds(&record.changed_by) {
        return Err("a view names a turn the conversation does not hold");
    }
    match held(views, record.view) {
        None if record.revision != 1 || record.ended || record.changed_by != record.turn => {
            Err("a view does not begin with its first revision")
        }
        None if of_turn(views, &record.turn) >= ViewRecord::MAX_PER_TURN => {
            Err("a turn shows more views than one may")
        }
        None => Ok(()),
        Some(held)
            if held.ended
                || held.turn != record.turn
                || held.revision.checked_add(1) != Some(record.revision) =>
        {
            Err("a view is not the next revision of the one held")
        }
        Some(_) => Ok(()),
    }
}

/// What holding a view replaced: its place and the record that was there.
#[derive(Debug)]
pub struct ViewFold(Option<(usize, ViewRecord)>);

/// Holds `record` in place of its earlier revision, or as a new view.
pub fn hold_view(views: &mut Vec<ViewRecord>, record: ViewRecord) -> ViewFold {
    match views.iter().position(|held| held.view == record.view) {
        Some(at) => ViewFold(Some((at, std::mem::replace(&mut views[at], record)))),
        None => {
            views.push(record);
            ViewFold(None)
        }
    }
}

/// Takes back the latest [`hold_view`].
pub fn unhold_view(views: &mut Vec<ViewRecord>, fold: ViewFold) {
    match fold.0 {
        Some((at, record)) => views[at] = record,
        None => {
            views.pop();
        }
    }
}

/// Checks the views of a whole saved conversation: no identity twice, each
/// names turns that are `held` and counts its revisions from 1, and no turn
/// shows more than it may.
///
/// # Errors
/// What is wrong with them.
pub fn check_views(views: &[ViewRecord], held: &HashSet<&ExecutionId>) -> Result<(), &'static str> {
    let mut known = HashSet::new();
    let mut shown: HashMap<&ExecutionId, usize> = HashMap::new();
    for record in views {
        if !held.contains(&record.turn) || !held.contains(&record.changed_by) {
            return Err("a view names a turn the conversation does not hold");
        }
        if record.revision == 0 || (record.ended && record.revision == 1) {
            return Err("a view's revisions count from 1");
        }
        if !known.insert(record.view) {
            return Err("a view is held twice");
        }
        let count = shown.entry(&record.turn).or_default();
        *count += 1;
        if *count > ViewRecord::MAX_PER_TURN {
            return Err("a turn shows more views than one may");
        }
    }
    Ok(())
}
