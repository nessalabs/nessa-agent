//! Which agent a step of the work is suggested for, and when a project's main
//! agent has to be told again who does what.

/// One step of a piece of work, whatever the work is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Step {
    /// Working out the steps first.
    Planning,
    /// Looking for gaps in the plan.
    PlanReview,
    /// Doing the task.
    Work,
    /// Checking the result before it is done.
    WorkReview,
    /// Writing down what was done.
    Docs,
}

impl Step {
    /// Every step, in the order the work goes.
    pub const ALL: [Self; 5] = [
        Self::Planning,
        Self::PlanReview,
        Self::Work,
        Self::WorkReview,
        Self::Docs,
    ];

    /// The step's name in a request, a record and a stored row.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::PlanReview => "plan_review",
            Self::Work => "work",
            Self::WorkReview => "work_review",
            Self::Docs => "docs",
        }
    }

    /// The step `value` names.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|step| step.as_str() == value)
    }

    /// The step this one checks, for a review.
    #[must_use]
    pub const fn checks(self) -> Option<Self> {
        match self {
            Self::PlanReview => Some(Self::Planning),
            Self::WorkReview => Some(Self::Work),
            Self::Planning | Self::Work | Self::Docs => None,
        }
    }
}

/// An agent that can start here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Candidate<Id> {
    /// Which agent.
    pub id: Id,
    /// Whether planning goes to it first.
    pub plans: bool,
}

/// The agent suggested for `step` from `available`, in their order. `checked`
/// is who does the step a review checks, and `worker` who does the work.
/// O(available).
#[must_use]
pub fn suggest<Id: Copy + PartialEq>(
    step: Step,
    available: &[Candidate<Id>],
    checked: Option<Id>,
    worker: Option<Id>,
) -> Option<Id> {
    let first = available.first().map(|candidate| candidate.id);
    match step {
        Step::Planning => available
            .iter()
            .find(|candidate| candidate.plans)
            .map(|candidate| candidate.id)
            .or(first),
        Step::Work | Step::Docs => first,
        Step::PlanReview | Step::WorkReview => {
            let mut another = None;
            for candidate in available {
                if Some(candidate.id) == checked {
                    continue;
                }
                if Some(candidate.id) != worker {
                    return Some(candidate.id);
                }
                another = another.or(Some(candidate.id));
            }
            another.or(first)
        }
    }
}

/// Whether a waiting note goes with the next turn: it says the current list,
/// and that list was not told yet.
#[must_use]
pub fn still_says<T: PartialEq>(waiting: &T, current: &T, told: Option<&T>) -> bool {
    waiting == current && told != Some(current)
}

/// Whether a note has to be left: the current list was not told, and no
/// waiting note says it. O(waiting).
#[must_use]
pub fn must_leave<T: PartialEq>(current: &T, told: Option<&T>, waiting: &[T]) -> bool {
    told != Some(current) && !waiting.iter().any(|note| note == current)
}
