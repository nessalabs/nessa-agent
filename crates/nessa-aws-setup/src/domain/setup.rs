#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Run(u64);

impl Run {
    pub const FIRST: Self = Self(1);

    fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub fn get(self) -> u64 {
        self.0
    }

    #[cfg(test)]
    pub(crate) const fn numbered(run: u64) -> Self {
        Self(run)
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ChangeSetId(String);

impl ChangeSetId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Seen {
    Missing,
    Foreign,
    InReview,
    Changing(Option<Offer>),
    FirstCreationFailed,
    Created {
        protected: bool,
        on_this_release: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Offer {
    Create,
    Update,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Failure {
    Undone(Option<Offer>),
    NotServing,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Step {
    Looking,
    Refused,
    Offering(Offer),
    Planning(Offer),
    Shown {
        set: ChangeSetId,
        offer: Offer,
    },
    Executing {
        set: ChangeSetId,
        offer: Offer,
    },
    Following {
        mine: Option<ChangeSetId>,
        offer: Option<Offer>,
    },
    Protecting(Option<Offer>),
    Repairing {
        on_this_release: bool,
    },
    Verifying(Option<Offer>),
    Removable,
    Removing,
    Ready,
    Failed(Failure),
}

impl Step {
    pub fn offer(&self) -> Option<Offer> {
        match self {
            Self::Offering(offer)
            | Self::Planning(offer)
            | Self::Shown { offer, .. }
            | Self::Executing { offer, .. } => Some(*offer),
            Self::Following { offer, .. }
            | Self::Protecting(offer)
            | Self::Verifying(offer)
            | Self::Failed(Failure::Undone(offer)) => *offer,
            Self::Looking
            | Self::Refused
            | Self::Repairing { .. }
            | Self::Removable
            | Self::Removing
            | Self::Ready
            | Self::Failed(Failure::NotServing) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExecuteAnswer {
    Started,
    AlreadyRan,
    NoLongerFits,
    Lost,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Settled {
    Applied(Option<ChangeSetId>),
    Undone(Option<ChangeSetId>),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Event {
    PlanPressed,
    BackPressed,
    ApprovePressed,
    RemovePressed,
    AgainPressed,
    Looked { run: Run, seen: Seen },
    Planned { run: Run, set: ChangeSetId },
    PlanRefused { run: Run },
    Executed { run: Run, answer: ExecuteAnswer },
    Settled { run: Run, settled: Settled },
    Protected { run: Run },
    Served { run: Run, serves: bool },
    Removed { run: Run },
}

impl Event {
    fn run(&self) -> Option<Run> {
        match self {
            Self::PlanPressed
            | Self::BackPressed
            | Self::ApprovePressed
            | Self::RemovePressed
            | Self::AgainPressed => None,
            Self::Looked { run, .. }
            | Self::Planned { run, .. }
            | Self::PlanRefused { run }
            | Self::Executed { run, .. }
            | Self::Settled { run, .. }
            | Self::Protected { run }
            | Self::Served { run, .. }
            | Self::Removed { run } => Some(*run),
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Effect {
    Look,
    Plan(Offer),
    Discard { set: ChangeSetId },
    Execute { set: ChangeSetId },
    Follow,
    Protect,
    AskRelease,
    Remove,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Setup {
    run: Run,
    step: Step,
}

impl Setup {
    pub fn start() -> (Self, Vec<Effect>) {
        (
            Self {
                run: Run::FIRST,
                step: Step::Looking,
            },
            vec![Effect::Look],
        )
    }

    pub fn run(&self) -> Run {
        self.run
    }

    pub fn step(&self) -> &Step {
        &self.step
    }

    fn at(&self, step: Step) -> Self {
        Self {
            run: self.run,
            step,
        }
    }

    fn look_again(&self) -> (Self, Vec<Effect>) {
        (
            Self {
                run: self.run.next(),
                step: Step::Looking,
            },
            vec![Effect::Look],
        )
    }

    fn after_protection(&self, on_this_release: bool) -> (Self, Vec<Effect>) {
        if on_this_release {
            (self.at(Step::Verifying(None)), vec![Effect::AskRelease])
        } else {
            (self.at(Step::Offering(Offer::Update)), Vec::new())
        }
    }

    pub fn apply(&self, event: Event) -> (Self, Vec<Effect>) {
        if event.run().is_some_and(|run| run != self.run) {
            return (self.clone(), Vec::new());
        }
        match (&self.step, event) {
            (Step::Looking, Event::Looked { seen, .. }) => match seen {
                Seen::Missing | Seen::InReview => {
                    (self.at(Step::Offering(Offer::Create)), Vec::new())
                }
                Seen::Foreign => (self.at(Step::Refused), Vec::new()),
                Seen::Changing(offer) => (
                    self.at(Step::Following { mine: None, offer }),
                    vec![Effect::Follow],
                ),
                Seen::FirstCreationFailed => (self.at(Step::Removable), Vec::new()),
                Seen::Created {
                    protected: false,
                    on_this_release,
                } => (
                    self.at(Step::Repairing { on_this_release }),
                    vec![Effect::Protect],
                ),
                Seen::Created {
                    protected: true,
                    on_this_release,
                } => self.after_protection(on_this_release),
            },
            (Step::Repairing { on_this_release }, Event::Protected { .. }) => {
                self.after_protection(*on_this_release)
            }
            (Step::Offering(offer), Event::PlanPressed) => {
                (self.at(Step::Planning(*offer)), vec![Effect::Plan(*offer)])
            }
            (Step::Planning(offer), Event::Planned { set, .. }) => {
                (self.at(Step::Shown { set, offer: *offer }), Vec::new())
            }
            (Step::Planning(_), Event::PlanRefused { .. }) => self.look_again(),
            (Step::Shown { set, .. }, Event::BackPressed) => {
                let (next, mut effects) = self.look_again();
                effects.insert(0, Effect::Discard { set: set.clone() });
                (next, effects)
            }
            (Step::Shown { set, offer }, Event::ApprovePressed) => (
                self.at(Step::Executing {
                    set: set.clone(),
                    offer: *offer,
                }),
                vec![Effect::Execute { set: set.clone() }],
            ),
            (Step::Executing { set, offer }, Event::Executed { answer, .. }) => match answer {
                ExecuteAnswer::Started | ExecuteAnswer::AlreadyRan => (
                    self.at(Step::Following {
                        mine: Some(set.clone()),
                        offer: Some(*offer),
                    }),
                    vec![Effect::Follow],
                ),
                ExecuteAnswer::NoLongerFits => self.look_again(),
                ExecuteAnswer::Lost => (self.clone(), vec![Effect::Execute { set: set.clone() }]),
            },
            (Step::Following { mine, offer }, Event::Settled { settled, .. }) => {
                match (mine, settled) {
                    (Some(mine), Settled::Applied(Some(last))) if *mine == last => {
                        (self.at(Step::Protecting(*offer)), vec![Effect::Protect])
                    }
                    (Some(mine), Settled::Undone(Some(last))) if *mine == last => {
                        (self.at(Step::Failed(Failure::Undone(*offer))), Vec::new())
                    }
                    _ => self.look_again(),
                }
            }
            (Step::Protecting(offer), Event::Protected { .. }) => {
                (self.at(Step::Verifying(*offer)), vec![Effect::AskRelease])
            }
            (Step::Verifying(_), Event::Served { serves, .. }) => {
                if serves {
                    (self.at(Step::Ready), Vec::new())
                } else {
                    (self.at(Step::Failed(Failure::NotServing)), Vec::new())
                }
            }
            (Step::Removable, Event::RemovePressed) => {
                (self.at(Step::Removing), vec![Effect::Remove])
            }
            (Step::Removing, Event::Removed { .. }) => self.look_again(),
            (
                Step::Looking
                | Step::Offering(_)
                | Step::Planning(_)
                | Step::Executing { .. }
                | Step::Following { .. }
                | Step::Protecting(_)
                | Step::Repairing { .. }
                | Step::Verifying(_)
                | Step::Removable
                | Step::Removing
                | Step::Failed(_),
                Event::AgainPressed,
            ) => self.look_again(),
            _ => (self.clone(), Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    fn sets() -> [ChangeSetId; 2] {
        [ChangeSetId::new("a"), ChangeSetId::new("b")]
    }

    fn events(run: Run) -> Vec<Event> {
        let mut events = vec![
            Event::PlanPressed,
            Event::BackPressed,
            Event::ApprovePressed,
            Event::RemovePressed,
            Event::AgainPressed,
        ];
        let earlier = Run(run.0.saturating_sub(1).max(1));
        for run in [run, earlier] {
            for seen in [
                Seen::Missing,
                Seen::Foreign,
                Seen::InReview,
                Seen::Changing(None),
                Seen::Changing(Some(Offer::Create)),
                Seen::Changing(Some(Offer::Update)),
                Seen::FirstCreationFailed,
                Seen::Created {
                    protected: false,
                    on_this_release: false,
                },
                Seen::Created {
                    protected: false,
                    on_this_release: true,
                },
                Seen::Created {
                    protected: true,
                    on_this_release: false,
                },
                Seen::Created {
                    protected: true,
                    on_this_release: true,
                },
            ] {
                events.push(Event::Looked { run, seen });
            }
            for set in sets() {
                events.push(Event::Planned {
                    run,
                    set: set.clone(),
                });
                for settled in [
                    Settled::Applied(Some(set.clone())),
                    Settled::Undone(Some(set.clone())),
                ] {
                    events.push(Event::Settled { run, settled });
                }
            }
            events.push(Event::Settled {
                run,
                settled: Settled::Applied(None),
            });
            events.push(Event::PlanRefused { run });
            for answer in [
                ExecuteAnswer::Started,
                ExecuteAnswer::AlreadyRan,
                ExecuteAnswer::NoLongerFits,
                ExecuteAnswer::Lost,
            ] {
                events.push(Event::Executed { run, answer });
            }
            events.push(Event::Protected { run });
            for serves in [false, true] {
                events.push(Event::Served { run, serves });
            }
            events.push(Event::Removed { run });
        }
        events
    }

    #[derive(Clone, Debug, Eq, Hash, PartialEq)]
    struct Walk {
        setup: Setup,
        approved: Option<ChangeSetId>,
        saw_first_creation_fail: bool,
        protected: bool,
        serves: bool,
    }

    fn every_transition(mut check: impl FnMut(&Walk, &Event, &Walk, &[Effect])) -> usize {
        let (setup, _) = Setup::start();
        let start = Walk {
            setup,
            approved: None,
            saw_first_creation_fail: false,
            protected: false,
            serves: false,
        };
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([start]);
        while let Some(walk) = queue.pop_front() {
            if walk.setup.run().get() > 3 {
                continue;
            }
            for event in events(walk.setup.run()) {
                let (setup, effects) = walk.setup.apply(event.clone());
                let fresh = setup.run() != walk.setup.run();
                let stale = event.run().is_some_and(|run| run != walk.setup.run());
                let mut next = Walk {
                    setup,
                    approved: walk.approved.clone(),
                    saw_first_creation_fail: walk.saw_first_creation_fail,
                    protected: walk.protected,
                    serves: walk.serves,
                };
                if fresh {
                    next.approved = None;
                    next.saw_first_creation_fail = false;
                    next.protected = false;
                    next.serves = false;
                } else if !stale && next.setup != walk.setup {
                    match (&walk.setup.step, &event) {
                        (Step::Shown { set, .. }, Event::ApprovePressed) => {
                            next.approved = Some(set.clone());
                        }
                        (
                            Step::Looking,
                            Event::Looked {
                                seen: Seen::FirstCreationFailed,
                                ..
                            },
                        ) => next.saw_first_creation_fail = true,
                        (
                            Step::Looking,
                            Event::Looked {
                                seen:
                                    Seen::Created {
                                        protected: true, ..
                                    },
                                ..
                            },
                        )
                        | (_, Event::Protected { .. }) => next.protected = true,
                        (_, Event::Served { serves: true, .. }) => next.serves = true,
                        _ => {}
                    }
                }
                check(&walk, &event, &next, &effects);
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
        seen.len()
    }

    #[test]
    fn spec_awsdep_009_only_the_approved_change_set_is_executed() {
        let mut executed = 0;
        every_transition(|_, _, after, effects| {
            for effect in effects {
                if let Effect::Execute { set } = effect {
                    executed += 1;
                    assert_eq!(after.approved.as_ref(), Some(set));
                    assert!(
                        matches!(&after.setup.step, Step::Executing { set: executing, .. } if executing == set)
                    );
                }
            }
        });
        assert!(executed > 0);
    }

    #[test]
    fn spec_awsdep_009_a_lost_execute_asks_for_the_same_change_set_again() {
        let set = ChangeSetId::new("a");
        let executing = Setup {
            run: Run::FIRST,
            step: Step::Executing {
                set: set.clone(),
                offer: Offer::Update,
            },
        };
        let (after, effects) = executing.apply(Event::Executed {
            run: Run::FIRST,
            answer: ExecuteAnswer::Lost,
        });
        assert_eq!(after, executing);
        assert_eq!(effects, vec![Effect::Execute { set: set.clone() }]);
        let (after, effects) = executing.apply(Event::Executed {
            run: Run::FIRST,
            answer: ExecuteAnswer::AlreadyRan,
        });
        assert_eq!(
            after.step,
            Step::Following {
                mine: Some(set),
                offer: Some(Offer::Update)
            }
        );
        assert_eq!(effects, vec![Effect::Follow]);
    }

    #[test]
    fn spec_awsdep_009_a_change_set_that_no_longer_fits_is_planned_again() {
        let executing = Setup {
            run: Run::FIRST,
            step: Step::Executing {
                set: ChangeSetId::new("a"),
                offer: Offer::Create,
            },
        };
        let (after, effects) = executing.apply(Event::Executed {
            run: Run::FIRST,
            answer: ExecuteAnswer::NoLongerFits,
        });
        assert_eq!(after.step, Step::Looking);
        assert_eq!(after.run, Run(2));
        assert_eq!(effects, vec![Effect::Look]);
    }

    #[test]
    fn spec_awsdep_009_an_answer_for_another_run_changes_nothing() {
        let mut stale = 0;
        every_transition(|before, event, after, effects| {
            if event.run().is_some_and(|run| run != before.setup.run()) {
                stale += 1;
                assert_eq!(before.setup, after.setup);
                assert!(effects.is_empty());
            }
        });
        assert!(stale > 0);
    }

    #[test]
    fn spec_awsdep_009_going_back_discards_the_shown_change_set() {
        let set = ChangeSetId::new("a");
        let shown = Setup {
            run: Run::FIRST,
            step: Step::Shown {
                set: set.clone(),
                offer: Offer::Create,
            },
        };
        let (after, effects) = shown.apply(Event::BackPressed);
        assert_eq!(after.run, Run(2));
        assert_eq!(effects, vec![Effect::Discard { set }, Effect::Look]);
    }

    #[test]
    fn spec_awsdep_010_only_a_stack_whose_first_creation_failed_is_removed() {
        let mut removed = 0;
        every_transition(|before, event, _, effects| {
            if effects.contains(&Effect::Remove) {
                removed += 1;
                assert!(before.saw_first_creation_fail);
                assert_eq!(before.setup.step, Step::Removable);
                assert_eq!(*event, Event::RemovePressed);
            }
        });
        assert!(removed > 0);
    }

    #[test]
    fn spec_awsdep_010_a_foreign_stack_ends_the_flow() {
        let (setup, _) = Setup::start();
        let (refused, effects) = setup.apply(Event::Looked {
            run: Run::FIRST,
            seen: Seen::Foreign,
        });
        assert_eq!(refused.step, Step::Refused);
        assert!(effects.is_empty());
        for event in events(Run::FIRST) {
            let (after, effects) = refused.apply(event);
            assert_eq!(after, refused);
            assert!(effects.is_empty());
        }
    }

    #[test]
    fn spec_awsdep_011_ready_follows_protection_and_the_gateways_own_answer() {
        let mut ready = 0;
        let states = every_transition(|before, _, after, _| {
            if after.setup.step == Step::Ready && before.setup.step != Step::Ready {
                ready += 1;
                assert!(after.protected);
                assert!(after.serves);
                assert!(matches!(before.setup.step, Step::Verifying(_)));
            }
        });
        assert!(ready > 0);
        assert!(states > 100);
    }

    #[test]
    fn spec_awsdep_011_a_stack_found_without_protection_is_repaired_first() {
        let (setup, _) = Setup::start();
        let (repairing, effects) = setup.apply(Event::Looked {
            run: Run::FIRST,
            seen: Seen::Created {
                protected: false,
                on_this_release: true,
            },
        });
        assert_eq!(effects, vec![Effect::Protect]);
        let (verifying, effects) = repairing.apply(Event::Protected { run: Run::FIRST });
        assert_eq!(verifying.step, Step::Verifying(None));
        assert_eq!(effects, vec![Effect::AskRelease]);
        let (failed, _) = verifying.apply(Event::Served {
            run: Run::FIRST,
            serves: false,
        });
        assert_eq!(failed.step, Step::Failed(Failure::NotServing));
    }

    #[test]
    fn spec_awsdep_021_what_was_approved_is_told_to_the_end() {
        for offer in [Offer::Create, Offer::Update] {
            let set = ChangeSetId::new("a");
            let run = Run::FIRST;
            let shown = Setup {
                run,
                step: Step::Shown {
                    set: set.clone(),
                    offer,
                },
            };
            let (executing, _) = shown.apply(Event::ApprovePressed);
            assert_eq!(executing.step.offer(), Some(offer));
            let (following, _) = executing.apply(Event::Executed {
                run,
                answer: ExecuteAnswer::Started,
            });
            assert_eq!(following.step.offer(), Some(offer));
            let (undone, _) = following.apply(Event::Settled {
                run,
                settled: Settled::Undone(Some(set.clone())),
            });
            assert_eq!(undone.step, Step::Failed(Failure::Undone(Some(offer))));
            assert_eq!(undone.step.offer(), Some(offer));
            let (protecting, _) = following.apply(Event::Settled {
                run,
                settled: Settled::Applied(Some(set)),
            });
            assert_eq!(protecting.step.offer(), Some(offer));
            let (verifying, _) = protecting.apply(Event::Protected { run });
            assert_eq!(verifying.step.offer(), Some(offer));
        }
    }

    #[test]
    fn spec_awsdep_021_a_change_found_under_way_is_told_as_what_aws_says_it_is() {
        for offer in [None, Some(Offer::Create), Some(Offer::Update)] {
            let (setup, _) = Setup::start();
            let (following, _) = setup.apply(Event::Looked {
                run: Run::FIRST,
                seen: Seen::Changing(offer),
            });
            assert_eq!(following.step.offer(), offer);
        }
    }
}
