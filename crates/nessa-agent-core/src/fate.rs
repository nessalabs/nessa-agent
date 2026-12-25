//! One message and every turn that resumed it, folded one saved step at a time.
//!
//! ```text
//! Fate::new(sent) -> step(Dispatched) -> step(Ended(Restart)) -> resume(saved) -> step(...)
//!                    applied(): may the words have been given, or still be?
//!                    owing(..): is the work owed, and what would settle it?
//! ```
//!
//! [`Fate`] has a fixed size and every step is constant work. It judges the
//! message's own turns; what later messages do to it is in
//! [`messages`](crate::messages).

/// Whether anything happened, as a caller is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Applied {
    /// The agent was not given the words, and nothing saved will give them.
    No,
    /// The agent may have been given them, or still may be.
    Unknown,
}

/// How a turn was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sent {
    /// Run at once, outside the queue. Never resumed.
    Immediate,
    /// Queued, or steered while no turn was running.
    Queued,
    /// Steered into a running turn. Once the agent did not take it, it waits
    /// as [`Self::Queued`] does.
    IntoRunningTurn,
}

/// Why a turn was stopped or ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
    /// The host shut down or restarted: the work is owed.
    Restart,
    /// The turn's own attempt failed: owed if every fault can be retried.
    Failed,
    /// The turn ahead of it failed, so it never ran: owed as [`Self::Failed`] is.
    RunnerStopped,
    /// A person stopped it or closed the session.
    Stopped,
    /// It finished, was withdrawn, or was given up. Nothing is owed.
    Final,
}

/// One fault of a failed turn, as it counts here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fault {
    /// Whether trying again can succeed.
    pub retryable: bool,
    /// Whether it is a usage limit.
    pub limit: bool,
    /// Whether it says something about the turn's work. A fault beside a known
    /// result does not: the result does.
    pub counts: bool,
}

/// What the faults of one turn add up to, however many there were.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Faults {
    retryable: bool,
    limit: bool,
    finished: bool,
}

impl Faults {
    /// No fault yet.
    pub const NONE: Self = Self {
        retryable: true,
        limit: false,
        finished: false,
    };

    /// These faults and one more.
    #[must_use]
    pub fn and(self, fault: Fault) -> Self {
        Self {
            retryable: self.retryable && (fault.retryable || !fault.counts),
            limit: self.limit || fault.limit,
            finished: self.finished,
        }
    }

    /// These faults beside a result the agent did reach: nothing is owed.
    #[must_use]
    pub fn beside_a_result(self) -> Self {
        Self {
            finished: true,
            ..self
        }
    }

    /// Whether trying the turn again can succeed.
    pub fn can_be_retried(self) -> bool {
        self.retryable && !self.finished
    }

    /// Whether one of them is a usage limit.
    pub fn is_limit(self) -> bool {
        self.limit
    }
}

/// The result a turn left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// The agent finished or refused the work.
    Finished,
    /// The turn was cancelled before it finished.
    Cancelled,
    /// The turn failed.
    Failed(Faults),
}

/// One saved step of a message's newest turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// The turn was handed to the agent.
    Dispatched,
    /// The agent took the steered words into its running turn.
    Joined,
    /// The words are known not to have reached the agent: a steer the agent did
    /// not take, or a message run at once that was stopped first.
    NotTaken,
    /// A stop was captured. It can be saved before the ending or after it.
    StopAsked(Cause),
    /// The turn's result. A failure recorded later replaces it, and carries
    /// what it replaced.
    Result(Outcome),
    /// The turn's ending. A message run at once has none: its result ends it.
    Ended(Cause),
    /// The host decided not to resume it. Its [`Cause::Final`] ending follows.
    Declined,
}

/// A step that contradicts the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contradiction;

/// Where a message is, from its own turns alone. Whether a later message holds it
/// back says nothing about that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stands {
    /// A process holds its newest turn, which waits, runs or is being ended.
    Held,
    /// Nobody holds it, and something is still to be done about it.
    Owed(Owing),
    /// It is over for good.
    Over,
}

/// What an owed message still needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owing {
    /// A new turn.
    Resume {
        /// Whether it never ran because the turn ahead of it failed.
        behind_a_failure: bool,
    },
    /// Only its ending written down: a person had already stopped it, or it is
    /// too late to send it.
    Ending,
    /// Only its result and ending written down: how it ended is known, and it does
    /// not go on.
    Finish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Turn {
    dispatched: bool,
    joined: bool,
    not_taken: bool,
    stop: Option<Cause>,
    result: Option<Outcome>,
    end: Option<Cause>,
    declined: bool,
}

impl Turn {
    const NEW: Self = Self {
        dispatched: false,
        joined: false,
        not_taken: false,
        stop: None,
        result: None,
        end: None,
        declined: false,
    };
}

/// One message and the turns that resumed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fate {
    sent: Sent,
    turn: Turn,
    given_before: bool,
    first_ran: bool,
    ran: bool,
    resumed: bool,
    unsaved: bool,
}

impl Fate {
    /// A message whose first turn was admitted. `saved` is whether the store
    /// confirmed it. A step whose save failed counts as lost for good, even if a
    /// later save carries it: only reading the store again can say otherwise.
    pub fn new(sent: Sent, saved: bool) -> Self {
        Self {
            sent,
            turn: Turn::NEW,
            given_before: false,
            first_ran: false,
            ran: false,
            resumed: false,
            unsaved: !saved,
        }
    }

    /// Fold in one step of the newest turn.
    ///
    /// # Errors
    /// A step that cannot follow the earlier ones, or that would make a message
    /// owed after its ending settled that it was not. The message is unchanged.
    pub fn step(&mut self, step: Step, saved: bool) -> Result<(), Contradiction> {
        let mut turn = self.turn;
        let owed = self.owing(false, false).is_some();
        let open = turn.end.is_none() && !turn.joined;
        let unsent = self.sent != Sent::Queued && !turn.dispatched && !turn.not_taken;
        let allowed = match step {
            Step::Dispatched => {
                open && !turn.dispatched
                    && turn.result.is_none()
                    && (self.sent == Sent::Queued
                        || (self.sent == Sent::IntoRunningTurn && turn.not_taken))
            }
            Step::Joined => open && unsent && self.sent == Sent::IntoRunningTurn,
            Step::NotTaken => open && unsent && turn.result != Some(Outcome::Finished),
            Step::StopAsked(_) => turn.stop.is_none(),
            Step::Result(Outcome::Failed(_)) => true,
            Step::Result(Outcome::Cancelled) => turn.result.is_none(),
            Step::Result(Outcome::Finished) => {
                let ran = turn.dispatched || turn.joined;
                turn.result.is_none() && (ran || (unsent && self.sent == Sent::Immediate))
            }
            Step::Ended(Cause::Final) => {
                open || owed || (turn.declined && turn.end != Some(Cause::Final))
            }
            Step::Ended(_) => open,
            Step::Declined => turn.end.is_some() && owed,
        };
        if !allowed {
            return Err(Contradiction);
        }
        match step {
            Step::Dispatched => turn.dispatched = true,
            Step::Joined => turn.joined = true,
            Step::NotTaken => turn.not_taken = true,
            Step::StopAsked(cause) => turn.stop = Some(cause),
            Step::Result(outcome) => turn.result = Some(outcome),
            Step::Ended(cause) => turn.end = Some(cause),
            Step::Declined => turn.declined = true,
        }
        let settled = turn.end.is_some() && self.turn.end.is_some() && !owed;
        if settled && (Self { turn, ..*self }).owing(false, false).is_some() {
            return Err(Contradiction);
        }
        self.turn = turn;
        self.first_ran |= turn.dispatched && !self.resumed;
        self.ran |= turn.dispatched;
        self.unsaved |= !saved;
        Ok(())
    }

    /// Start the turn that resumes this message.
    ///
    /// # Errors
    /// The message's ending is not written down, or it is not owed a turn.
    pub fn resume(&mut self, saved: bool) -> Result<(), Contradiction> {
        let owed = matches!(self.owing(false, false), Some(Owing::Resume { .. }));
        if self.turn.end.is_none() || !owed {
            return Err(Contradiction);
        }
        self.given_before = self.may_have_been_given();
        self.sent = Sent::Queued;
        self.turn = Turn::NEW;
        self.resumed = true;
        self.unsaved |= !saved;
        Ok(())
    }

    /// Whether the agent may have been given the words, in any turn.
    pub fn may_have_been_given(&self) -> bool {
        self.given_before
            || self.turn.dispatched
            || self.turn.joined
            || match self.sent {
                Sent::Queued => false,
                Sent::Immediate | Sent::IntoRunningTurn => !self.turn.not_taken,
            }
    }

    /// Whether the host ended the newest turn before the agent was given the words
    /// in any turn, and nobody stopped it or decided about it since. Unless it is
    /// still owed a turn it will never be sent, and sending it again is safe.
    pub fn was_left_unsent(&self) -> bool {
        let turn = &self.turn;
        let host = |cause| matches!(cause, Cause::Restart | Cause::RunnerStopped);
        turn.end.is_some_and(host)
            && turn.stop.is_none_or(host)
            && !turn.declined
            && !self.may_have_been_given()
    }

    /// Whether the newest turn's ending is written down.
    pub(crate) fn is_ended(&self) -> bool {
        self.turn.end.is_some()
    }

    fn has_ended(&self) -> bool {
        let run_at_once = self.sent == Sent::Immediate;
        self.turn.end.is_some() || (run_at_once && self.turn.result.is_some())
    }

    /// What a caller is told, from this message's own turns alone.
    pub fn applied(&self) -> Applied {
        let settled = self.has_ended() && !self.unsaved && self.owing(false, false).is_none();
        if settled && !self.may_have_been_given() {
            Applied::No
        } else {
            Applied::Unknown
        }
    }

    /// What the newest turn is owed. `superseded` is whether a later message has
    /// moved the session past it, which rules out retrying a failure. For a
    /// [waiting steer](Self::waits_as_a_steer) it is whether a later message ran,
    /// which leaves it only its ending. `live` is whether this process holds the
    /// turn.
    pub fn owing(&self, superseded: bool, live: bool) -> Option<Owing> {
        let turn = &self.turn;
        let never_a_turn = match self.sent {
            Sent::Immediate => true,
            Sent::Queued => false,
            Sent::IntoRunningTurn => !turn.not_taken,
        };
        if turn.declined || turn.joined || never_a_turn {
            return None;
        }
        if turn.result == Some(Outcome::Finished) {
            return (turn.end.is_none() && !live).then_some(Owing::Finish);
        }
        let retry = |cause| {
            (!superseded && self.failure_can_be_retried()).then_some(Owing::Resume {
                behind_a_failure: cause == Cause::RunnerStopped,
            })
        };
        let too_late = superseded && self.waits_as_a_steer();
        let resume = (!too_late).then_some(Owing::Resume {
            behind_a_failure: false,
        });
        let ending = Some(Owing::Ending);
        let settled = Some(Owing::Finish);
        match turn.end {
            Some(Cause::Restart) => resume,
            Some(cause @ (Cause::Failed | Cause::RunnerStopped)) => retry(cause),
            Some(Cause::Stopped | Cause::Final) => None,
            None if live => None,
            None => match (turn.stop, turn.result) {
                (Some(Cause::Failed | Cause::Final), _) => None,
                (Some(Cause::Stopped), _) => ending,
                (_, Some(Outcome::Failed(_))) => retry(Cause::Failed).or(settled),
                (None, Some(Outcome::Cancelled)) => settled,
                (Some(Cause::RunnerStopped), _) => retry(Cause::RunnerStopped).or(ending),
                (None | Some(Cause::Restart), _) => resume.or(ending),
            },
        }
    }

    /// Where it is. `live` is whether this process holds its newest turn.
    pub fn stands(&self, live: bool) -> Stands {
        match self.owing(false, live) {
            _ if live => Stands::Held,
            Some(owing) => Stands::Owed(owing),
            None => Stands::Over,
        }
    }

    /// Whether its newest turn only waited, and nothing says that it was stopped.
    pub(crate) fn waited(&self) -> bool {
        let turn = &self.turn;
        !turn.dispatched && turn.stop.is_none() && turn.result.is_none() && turn.end.is_none()
    }

    /// Whether its words were steered at a running turn, were not taken, and wait
    /// in the queue instead.
    pub(crate) fn waits_as_a_steer(&self) -> bool {
        self.sent == Sent::IntoRunningTurn && !self.turn.dispatched
    }

    fn failure_can_be_retried(&self) -> bool {
        matches!(self.turn.stop, None | Some(Cause::RunnerStopped))
            && match self.turn.result {
                None | Some(Outcome::Cancelled) => true,
                Some(Outcome::Finished) => false,
                Some(Outcome::Failed(faults)) => faults.can_be_retried(),
            }
    }

    /// Whether the newest turn ended in a usage limit.
    pub fn hit_a_limit(&self) -> bool {
        matches!(self.turn.result, Some(Outcome::Failed(faults)) if faults.is_limit())
    }

    /// Whether any turn of it ran, so nothing that waited before it can follow.
    /// A message run at once runs as soon as it is admitted.
    pub(crate) fn has_run(&self) -> bool {
        self.ran || (self.sent == Sent::Immediate && !self.turn.not_taken)
    }

    /// Whether it moved the session on and nothing can undo that. `may_step` is
    /// whether another step of it can follow.
    pub(crate) fn moved_on_for_good(&self, may_step: bool) -> bool {
        let ended = self.turn.end.is_some() || self.turn.joined;
        self.first_ran || ((ended || !may_step) && self.moved_on(false))
    }

    /// Whether the host declined it and the ending that says so is still to be
    /// saved.
    pub(crate) fn awaits_its_ending(&self) -> bool {
        self.turn.declined && self.turn.end != Some(Cause::Final)
    }

    /// Whether this message moved the session past the failures before it: its
    /// first turn ran, or it ended for good or is live without being resumed.
    pub fn moved_on(&self, live: bool) -> bool {
        self.first_ran
            || (self.sent != Sent::Immediate && !self.resumed && self.owing(false, live).is_none())
    }
}

#[cfg(kani)]
impl Fate {
    pub(crate) fn any(
        sent: Sent,
        stop: Option<Cause>,
        result: Option<Outcome>,
        end: Option<Cause>,
    ) -> Self {
        Self {
            sent,
            turn: Turn {
                dispatched: kani::any(),
                joined: kani::any(),
                not_taken: kani::any(),
                stop,
                result,
                end,
                declined: kani::any(),
            },
            given_before: kani::any(),
            first_ran: kani::any(),
            ran: kani::any(),
            resumed: kani::any(),
            unsaved: kani::any(),
        }
    }

    pub(crate) fn never_settled(&self) -> bool {
        let turn = &self.turn;
        let waited_or_ran = match self.sent {
            Sent::Immediate => false,
            Sent::Queued => true,
            Sent::IntoRunningTurn => turn.not_taken,
        };
        let unended = turn.end.is_none();
        let stoppable = !matches!(turn.stop, Some(Cause::Failed | Cause::Final));
        waited_or_ran && unended && stoppable && !turn.joined
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.turn.result == Some(Outcome::Finished)
    }

    pub(crate) fn ended_owing_nothing(&self) -> bool {
        self.turn.end.is_some() && self.owing(false, false).is_none()
    }

    pub(crate) fn holds(&self) -> bool {
        let turn = &self.turn;
        let steered = self.sent == Sent::IntoRunningTurn;
        let joined =
            !turn.joined || (steered && !turn.not_taken && !turn.dispatched && turn.end.is_none());
        let dispatched =
            !turn.dispatched || self.sent == Sent::Queued || (steered && turn.not_taken);
        let not_taken = !turn.not_taken || self.sent != Sent::Queued;
        let resumed = !self.resumed || self.sent == Sent::Queued;
        let before = !self.given_before || self.resumed;
        let first = self.first_ran == turn.dispatched || self.resumed;
        let ran = self.ran || !(turn.dispatched || self.first_ran);
        let declined = !turn.declined || turn.end.is_some();
        let finished = turn.result != Some(Outcome::Finished)
            || turn.dispatched
            || turn.joined
            || (self.sent == Sent::Immediate && !turn.not_taken);
        joined
            && dispatched
            && not_taken
            && resumed
            && before
            && first
            && ran
            && declined
            && finished
    }
}
