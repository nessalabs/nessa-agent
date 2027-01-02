pub const SCOPED_ALLOW_MIN_CONSECUTIVE_ALLOWS: u32 = 5;
pub const SCOPED_ALLOW_MIN_CUMULATIVE_WAIT_MS: u64 = 30_000;
pub const AUTO_RULE_PAUSE_MIN_REVERSALS: u32 = 2;
pub const SCOPED_FORBID_MIN_CONSECUTIVE_DENIES: u32 = 3;
pub const DEFAULT_SCOPE_CAPACITY: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HumanDecision {
    Allow,
    Deny,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionObservation<Scope> {
    pub scope_key: Scope,
    pub human_decision: HumanDecision,
    pub wait_ms: u64,
    pub followed_by_stop_or_undo_within_60s: bool,
    pub existing_auto_rule: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum PermissionEvolutionProposal<Scope> {
    SuggestScopedAllow { scope_key: Scope },
    SuggestPauseAutoRule { scope_key: Scope },
    SuggestScopedForbid { scope_key: Scope },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScopePermissionState {
    pub(crate) consecutive_human_allows: u32,
    pub(crate) consecutive_human_denies: u32,
    pub(crate) human_denies: u32,
    pub(crate) cumulative_wait_ms: u64,
    pub(crate) post_allow_reversals: u32,
    pub(crate) auto_rule_reversals: u32,
    pub(crate) tainted_by_prior_eviction: bool,
}

impl ScopePermissionState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            consecutive_human_allows: 0,
            consecutive_human_denies: 0,
            human_denies: 0,
            cumulative_wait_ms: 0,
            post_allow_reversals: 0,
            auto_rule_reversals: 0,
            tainted_by_prior_eviction: false,
        }
    }

    pub(crate) const fn new_tainted() -> Self {
        Self {
            tainted_by_prior_eviction: true,
            ..Self::new()
        }
    }

    #[must_use]
    pub const fn consecutive_human_allows(self) -> u32 {
        self.consecutive_human_allows
    }

    #[must_use]
    pub const fn human_denies(self) -> u32 {
        self.human_denies
    }

    #[must_use]
    pub const fn cumulative_wait_ms(self) -> u64 {
        self.cumulative_wait_ms
    }

    #[must_use]
    pub const fn post_allow_reversals(self) -> u32 {
        self.post_allow_reversals
    }

    #[must_use]
    pub const fn is_tainted(self) -> bool {
        self.human_denies > 0 || self.post_allow_reversals > 0 || self.tainted_by_prior_eviction
    }

    #[must_use]
    pub const fn invariant(self) -> bool {
        self.consecutive_human_denies <= self.human_denies
            && !(self.consecutive_human_allows > 0 && self.consecutive_human_denies > 0)
            && self.auto_rule_reversals <= self.post_allow_reversals
    }

    #[must_use]
    pub fn observe<Scope: Copy>(
        self,
        obs: PermissionObservation<Scope>,
    ) -> (Self, Option<PermissionEvolutionProposal<Scope>>) {
        let mut next = self;
        if !obs.existing_auto_rule {
            next.auto_rule_reversals = 0;
        }
        match obs.human_decision {
            HumanDecision::Deny => {
                next.consecutive_human_allows = 0;
                next.human_denies = next.human_denies.saturating_add(1);
                next.consecutive_human_denies = next
                    .consecutive_human_denies
                    .saturating_add(1)
                    .min(next.human_denies);
                let proposal = (next.consecutive_human_denies
                    >= SCOPED_FORBID_MIN_CONSECUTIVE_DENIES)
                    .then_some(PermissionEvolutionProposal::SuggestScopedForbid {
                        scope_key: obs.scope_key,
                    });
                (next, proposal)
            }
            HumanDecision::Allow if obs.followed_by_stop_or_undo_within_60s => {
                next.consecutive_human_denies = 0;
                next.consecutive_human_allows = 0;
                next.post_allow_reversals = next.post_allow_reversals.saturating_add(1);
                if obs.existing_auto_rule {
                    next.auto_rule_reversals = next
                        .auto_rule_reversals
                        .saturating_add(1)
                        .min(next.post_allow_reversals);
                }
                let proposal = (obs.existing_auto_rule
                    && next.auto_rule_reversals >= AUTO_RULE_PAUSE_MIN_REVERSALS)
                    .then_some(PermissionEvolutionProposal::SuggestPauseAutoRule {
                        scope_key: obs.scope_key,
                    });
                (next, proposal)
            }
            HumanDecision::Allow if !obs.existing_auto_rule => {
                next.consecutive_human_denies = 0;
                next.consecutive_human_allows = next.consecutive_human_allows.saturating_add(1);
                next.cumulative_wait_ms = next.cumulative_wait_ms.saturating_add(obs.wait_ms);
                let allow = next.consecutive_human_allows >= SCOPED_ALLOW_MIN_CONSECUTIVE_ALLOWS
                    && next.human_denies == 0
                    && next.cumulative_wait_ms >= SCOPED_ALLOW_MIN_CUMULATIVE_WAIT_MS
                    && next.post_allow_reversals == 0
                    && !next.tainted_by_prior_eviction;
                (
                    next,
                    allow.then_some(PermissionEvolutionProposal::SuggestScopedAllow {
                        scope_key: obs.scope_key,
                    }),
                )
            }
            HumanDecision::Allow => {
                next.consecutive_human_denies = 0;
                (next, None)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PermissionEvolutionCore<Scope, const CAPACITY: usize = DEFAULT_SCOPE_CAPACITY> {
    pub(crate) entries: [Option<(Scope, ScopePermissionState)>; CAPACITY],
    pub(crate) overflow_had_deny_or_reversal: bool,
}

impl<Scope: Copy + Eq, const CAPACITY: usize> Default for PermissionEvolutionCore<Scope, CAPACITY> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Scope: Copy + Eq, const CAPACITY: usize> PermissionEvolutionCore<Scope, CAPACITY> {
    #[must_use]
    pub const fn new() -> Self {
        assert!(CAPACITY > 0);
        Self {
            entries: [None; CAPACITY],
            overflow_had_deny_or_reversal: false,
        }
    }

    #[must_use]
    pub fn state_for(&self, scope_key: Scope) -> Option<ScopePermissionState> {
        let mut idx = 0;
        while idx < CAPACITY {
            if let Some((key, state)) = self.entries[idx] {
                if key == scope_key {
                    return Some(state);
                }
            }
            idx += 1;
        }
        None
    }

    #[must_use]
    pub const fn overflow_had_deny_or_reversal(&self) -> bool {
        self.overflow_had_deny_or_reversal
    }

    #[must_use]
    pub fn invariant(&self) -> bool {
        if CAPACITY == 0 {
            return false;
        }
        let mut i = 0;
        while i < CAPACITY {
            if let Some((key_i, state_i)) = self.entries[i] {
                if !state_i.invariant()
                    || (self.overflow_had_deny_or_reversal && !state_i.is_tainted())
                {
                    return false;
                }
                let mut j = i + 1;
                while j < CAPACITY {
                    if matches!(self.entries[j], Some((key_j, _)) if key_i == key_j) {
                        return false;
                    }
                    j += 1;
                }
            }
            i += 1;
        }
        true
    }

    pub fn observe(
        &mut self,
        obs: PermissionObservation<Scope>,
    ) -> Option<PermissionEvolutionProposal<Scope>> {
        let slot = self.find_or_allocate_slot(obs.scope_key);
        let base = if self.overflow_had_deny_or_reversal {
            ScopePermissionState::new_tainted()
        } else {
            ScopePermissionState::new()
        };
        let current = self.entries[slot].map_or(base, |(_, state)| state);
        let (next, proposal) = current.observe(obs);
        self.entries[slot] = Some((obs.scope_key, next));
        proposal
    }

    fn find_or_allocate_slot(&mut self, scope_key: Scope) -> usize {
        let (mut first_empty, mut first_untainted, mut idx) = (None, None, 0);
        while idx < CAPACITY {
            match self.entries[idx] {
                Some((existing, _)) if existing == scope_key => return idx,
                Some((_, state)) if first_untainted.is_none() && !state.is_tainted() => {
                    first_untainted = Some(idx);
                }
                None if first_empty.is_none() => first_empty = Some(idx),
                _ => {}
            }
            idx += 1;
        }
        if let Some(empty_idx) = first_empty {
            return empty_idx;
        }
        if let Some(clean_idx) = first_untainted {
            self.entries[clean_idx] = None;
            return clean_idx;
        }
        self.overflow_had_deny_or_reversal = true;
        self.entries[0] = None;
        0
    }
}
