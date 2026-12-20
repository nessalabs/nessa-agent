#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum GateFastPath {
    AllowCached,
    Evaluate,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct VisitorGateState {
    cached_gen: Option<u64>,
    cached_until_ms: u64,
    denied_gen: Option<u64>,
    denied_count: u64,
}

impl VisitorGateState {
    pub const fn new() -> Self {
        Self {
            cached_gen: None,
            cached_until_ms: 0,
            denied_gen: None,
            denied_count: 0,
        }
    }

    pub const fn denied_count(&self) -> u64 {
        self.denied_count
    }

    pub const fn cached_gen(&self) -> Option<u64> {
        self.cached_gen
    }

    pub const fn cached_until_ms(&self) -> u64 {
        self.cached_until_ms
    }

    pub const fn decide_fast_path(&self, current_gen: u64, now_ms: u64) -> GateFastPath {
        match self.cached_gen {
            Some(gen) if gen == current_gen && now_ms < self.cached_until_ms => {
                GateFastPath::AllowCached
            }
            _ => GateFastPath::Evaluate,
        }
    }

    pub fn record_allow(&mut self, current_gen: u64, until_ms: u64) {
        self.cached_gen = Some(current_gen);
        self.cached_until_ms = until_ms;
    }

    pub fn record_deny(&mut self, current_gen: u64) -> bool {
        self.cached_gen = None;
        if self.denied_gen == Some(current_gen) {
            return false;
        }
        self.denied_gen = Some(current_gen);
        self.denied_count = self.denied_count.saturating_add(1);
        true
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct OfferState {
    pub revision: u64,
    pub live: bool,
    pub mark: u64,
}

impl OfferState {
    pub const fn admits(self, dialed_revision: u64) -> bool {
        self.live && self.mark < dialed_revision && dialed_revision <= self.revision
    }

    pub const fn apply_offer(prev: Option<Self>) -> Self {
        match prev {
            Some(entry) if entry.live => entry,
            Some(entry) => Self {
                revision: entry.revision.saturating_add(1),
                live: true,
                mark: entry.mark,
            },
            None => Self {
                revision: 1,
                live: true,
                mark: 0,
            },
        }
    }

    pub const fn apply_withdraw(prev: Option<Self>) -> Option<Self> {
        match prev {
            Some(entry) if entry.live => Some(Self {
                revision: entry.revision,
                live: false,
                mark: entry.revision,
            }),
            other => other,
        }
    }

    pub const fn apply_rejoin_resend(self) -> Self {
        if self.live {
            Self {
                revision: self.revision.saturating_add(1),
                live: true,
                mark: self.mark,
            }
        } else {
            self
        }
    }

    pub const fn seed_from_view(current: Option<Self>, view_rev: u64) -> Option<Self> {
        if view_rev == 0 {
            return current;
        }
        match current {
            None => Some(Self {
                revision: view_rev,
                live: true,
                mark: view_rev.saturating_sub(1),
            }),
            Some(existing) if existing.revision < view_rev => {
                let floor_mark = view_rev.saturating_sub(1);
                let mark = if existing.live || existing.mark >= floor_mark {
                    existing.mark
                } else {
                    floor_mark
                };
                Some(Self {
                    revision: view_rev,
                    live: true,
                    mark,
                })
            }
            Some(existing) => Some(existing),
        }
    }

    pub const fn restore_live(current: Option<Self>, floor: u64) -> (Self, bool) {
        let min_rev = if floor == 0 { 1 } else { floor };
        match current {
            Some(entry) if entry.live => (entry, false),
            Some(entry) => {
                let base = if entry.revision >= min_rev {
                    entry.revision
                } else {
                    min_rev
                };
                (
                    Self {
                        revision: base.saturating_add(1),
                        live: true,
                        mark: entry.mark,
                    },
                    true,
                )
            }
            None => (
                Self {
                    revision: min_rev,
                    live: true,
                    mark: min_rev.saturating_sub(1),
                },
                true,
            ),
        }
    }

    pub const fn seed_withdrawn_floor(current: Option<Self>, floor: u64) -> Option<Self> {
        if floor == 0 {
            return current;
        }
        match current {
            None => Some(Self {
                revision: floor,
                live: false,
                mark: floor,
            }),
            Some(entry) if entry.live => Some(entry),
            Some(entry) if entry.revision < floor => {
                let mark = if entry.mark >= floor {
                    entry.mark
                } else {
                    floor
                };
                Some(Self {
                    revision: floor,
                    live: false,
                    mark,
                })
            }
            Some(entry) => Some(entry),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct StatementStamp {
    pub registry_revision: u64,
    pub issued_at_ms: u64,
}

impl StatementStamp {
    pub const fn is_older_than(self, held: Self) -> bool {
        self.registry_revision < held.registry_revision
            || (self.registry_revision == held.registry_revision
                && self.issued_at_ms < held.issued_at_ms)
    }

    pub const fn is_strictly_newer_than(self, current: Self) -> bool {
        self.registry_revision > current.registry_revision
            || (self.registry_revision == current.registry_revision
                && self.issued_at_ms > current.issued_at_ms)
    }
}

pub const fn visitor_session_deadline_ms(
    statement_until_ms: u64,
    view_signed_at_ms: u64,
    max_age_ms: u64,
) -> u64 {
    let view_deadline = view_signed_at_ms.saturating_add(max_age_ms);
    if statement_until_ms < view_deadline {
        statement_until_ms
    } else {
        view_deadline
    }
}

pub const fn is_visitor_past_age(
    now_ms: u64,
    statement_until_ms: u64,
    view_signed_at_ms: u64,
    max_age_ms: u64,
) -> bool {
    now_ms >= visitor_session_deadline_ms(statement_until_ms, view_signed_at_ms, max_age_ms)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct VisitorEndSlot {
    live: bool,
    ended: bool,
    end_count: u8,
}

impl VisitorEndSlot {
    pub const fn admitted() -> Self {
        Self {
            live: true,
            ended: false,
            end_count: 0,
        }
    }

    pub const fn can_call(self) -> bool {
        self.live && !self.ended
    }

    pub const fn end_count(self) -> u8 {
        self.end_count
    }

    pub fn end_once(&mut self) -> bool {
        if !self.live || self.ended {
            return false;
        }
        self.live = false;
        self.ended = true;
        self.end_count = self.end_count.saturating_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitor_gate_cache_and_deny_once_per_generation() {
        let mut gate = VisitorGateState::new();
        assert_eq!(gate.decide_fast_path(1, 100), GateFastPath::Evaluate);
        gate.record_allow(1, 200);
        assert_eq!(gate.decide_fast_path(1, 150), GateFastPath::AllowCached);
        assert_eq!(gate.decide_fast_path(1, 200), GateFastPath::Evaluate);
        assert_eq!(gate.decide_fast_path(2, 150), GateFastPath::Evaluate);
        assert!(gate.record_deny(2));
        assert!(!gate.record_deny(2));
        assert_eq!(gate.denied_count(), 1);
        assert!(gate.record_deny(3));
        assert_eq!(gate.denied_count(), 2);
    }

    #[test]
    fn offer_state_fences_withdrawn_revisions() {
        let o1 = OfferState::apply_offer(None);
        assert!(o1.live && o1.revision == 1 && o1.admits(1));
        let o1_dup = OfferState::apply_offer(Some(o1));
        assert_eq!(o1_dup, o1);
        let w1 = OfferState::apply_withdraw(Some(o1)).unwrap();
        assert!(!w1.live && w1.mark == 1 && !w1.admits(1));
        let o2 = OfferState::apply_offer(Some(w1));
        assert!(o2.live && o2.revision == 2 && !o2.admits(1) && o2.admits(2));
    }

    #[test]
    fn offer_state_restore_helpers_preserve_live_mark_and_withdrawn_floor() {
        let seeded = OfferState::seed_from_view(None, 1).unwrap();
        assert_eq!(
            seeded,
            OfferState {
                revision: 1,
                live: true,
                mark: 0
            }
        );
        let (restored, should_publish) = OfferState::restore_live(Some(seeded), 3);
        assert_eq!(restored, seeded);
        assert!(!should_publish);
        assert!(restored.admits(1));

        let raised_view = OfferState::seed_from_view(Some(seeded), 5).unwrap();
        assert_eq!(
            raised_view,
            OfferState {
                revision: 5,
                live: true,
                mark: 0
            }
        );
        assert!(raised_view.admits(1));
        assert!(raised_view.admits(5));

        let withdrawn_floor = OfferState::seed_withdrawn_floor(None, 2).unwrap();
        assert_eq!(
            withdrawn_floor,
            OfferState {
                revision: 2,
                live: false,
                mark: 2
            }
        );
        let reoffered = OfferState::apply_offer(Some(withdrawn_floor));
        assert_eq!(
            reoffered,
            OfferState {
                revision: 3,
                live: true,
                mark: 2
            }
        );
        assert!(!reoffered.admits(1));
        assert!(!reoffered.admits(2));
        assert!(reoffered.admits(3));
    }

    #[test]
    fn visitor_end_slot_ends_at_most_once() {
        let mut slot = VisitorEndSlot::admitted();
        assert!(slot.can_call());
        assert!(slot.end_once());
        assert!(!slot.can_call());
        assert!(!slot.end_once());
        assert_eq!(slot.end_count(), 1);
    }
}
