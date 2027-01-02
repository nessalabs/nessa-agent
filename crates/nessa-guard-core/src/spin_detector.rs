pub const IDENTICAL_FAILURE_STREAK_THRESHOLD: u32 = 3;
pub const EDIT_OSCILLATION_MIN_STATES: u32 = 4;
pub const UNPRODUCTIVE_BURN_MIN_TOOL_CALLS: u32 = 12;
pub const DEFAULT_PATH_RING_CAPACITY: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolCallKind {
    Command,
    VerificationCommand,
    NonCommandRead,
    Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolCallOutcome {
    Succeeded,
    ExecutedFault,
    DeniedByPerson,
    DeniedByPolicy,
}

impl ToolCallOutcome {
    #[must_use]
    pub const fn is_denial(self) -> bool {
        matches!(self, Self::DeniedByPerson | Self::DeniedByPolicy)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextUsage {
    pub burned_tokens_since_user_input: u64,
    pub context_window_tokens: u64,
}

impl ContextUsage {
    #[must_use]
    pub const fn meets_quarter_window_burn(self) -> bool {
        self.context_window_tokens > 0
            && self.burned_tokens_since_user_input >= self.context_window_tokens.div_ceil(4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinStep<Id> {
    UserInput,
    ToolCall {
        tool_id: Id,
        target_fingerprint: Id,
        kind: ToolCallKind,
        outcome: ToolCallOutcome,
    },
    FileEdit {
        path_id: Id,
        before_blob: Option<Id>,
        after_blob: Id,
    },
    ContextUsage(ContextUsage),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum SpinVerdict {
    IdenticalFailureStreak { count: u32 },
    EditRevertOscillation { cycles: u32 },
    UnproductiveContextBurn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailureStreak<Id> {
    pub tool_id: Id,
    pub target_fingerprint: Id,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PathEditHistory<Id> {
    pub(crate) path_id: Id,
    pub(crate) prev2_blob: Option<Id>,
    pub(crate) prev1_blob: Option<Id>,
    pub(crate) alternating_states: u32,
}

impl<Id: Copy + Eq> PathEditHistory<Id> {
    const fn new(path_id: Id) -> Self {
        Self {
            path_id,
            prev2_blob: None,
            prev1_blob: None,
            alternating_states: 0,
        }
    }

    pub(crate) fn invariant(self) -> bool {
        match self.alternating_states {
            0 => self.prev1_blob.is_none() && self.prev2_blob.is_none(),
            1 => self.prev1_blob.is_some() && self.prev2_blob.is_none(),
            _ => matches!((self.prev1_blob, self.prev2_blob), (Some(a), Some(b)) if a != b),
        }
    }

    fn record_blob(&mut self, blob: Id) {
        match self.prev1_blob {
            Some(p1) if p1 == blob => {}
            None => {
                self.prev1_blob = Some(blob);
                self.prev2_blob = None;
                self.alternating_states = 1;
            }
            Some(p1) => {
                self.alternating_states = if self.prev2_blob == Some(blob) {
                    self.alternating_states.saturating_add(1).max(2)
                } else {
                    2
                };
                self.prev2_blob = Some(p1);
                self.prev1_blob = Some(blob);
            }
        }
    }

    fn reset_after_passing_command(&mut self) {
        if self.prev1_blob.is_some() {
            self.prev2_blob = None;
            self.alternating_states = 1;
        }
    }

    const fn oscillation_cycles(self) -> u32 {
        if self.alternating_states >= EDIT_OSCILLATION_MIN_STATES {
            (self.alternating_states - 2) / 2
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpinDetectorCore<Id, const MAX_PATHS: usize = DEFAULT_PATH_RING_CAPACITY> {
    pub(crate) streak: Option<FailureStreak<Id>>,
    pub(crate) read_streak: Option<FailureStreak<Id>>,
    pub(crate) paths: [Option<PathEditHistory<Id>>; MAX_PATHS],
    pub(crate) next_evict_slot: usize,
    pub(crate) failed_command_since_pass: bool,
    pub(crate) executed_tool_calls_since_user_input: u32,
    pub(crate) executed_faults_since_user_input: u32,
    pub(crate) passing_verifications_since_user_input: u32,
    pub(crate) context_usage: ContextUsage,
}

impl<Id: Copy + Eq, const MAX_PATHS: usize> Default for SpinDetectorCore<Id, MAX_PATHS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<Id: Copy + Eq, const MAX_PATHS: usize> SpinDetectorCore<Id, MAX_PATHS> {
    #[must_use]
    pub const fn new() -> Self {
        assert!(MAX_PATHS > 0);
        Self {
            streak: None,
            read_streak: None,
            paths: [None; MAX_PATHS],
            next_evict_slot: 0,
            failed_command_since_pass: false,
            executed_tool_calls_since_user_input: 0,
            executed_faults_since_user_input: 0,
            passing_verifications_since_user_input: 0,
            context_usage: ContextUsage {
                burned_tokens_since_user_input: 0,
                context_window_tokens: 0,
            },
        }
    }

    #[must_use]
    pub const fn identical_failure_streak(&self) -> Option<FailureStreak<Id>> {
        if self.streak.is_some() {
            self.streak
        } else {
            self.read_streak
        }
    }

    #[must_use]
    pub const fn executed_tool_calls_since_user_input(&self) -> u32 {
        self.executed_tool_calls_since_user_input
    }

    #[must_use]
    pub const fn executed_faults_since_user_input(&self) -> u32 {
        self.executed_faults_since_user_input
    }

    #[must_use]
    pub const fn passing_verifications_since_user_input(&self) -> u32 {
        self.passing_verifications_since_user_input
    }

    #[must_use]
    pub fn invariant(&self) -> bool {
        if MAX_PATHS == 0
            || self.next_evict_slot >= MAX_PATHS
            || self.executed_faults_since_user_input > self.executed_tool_calls_since_user_input
            || matches!(self.streak, Some(s) if s.count == 0)
            || matches!(self.read_streak, Some(s) if s.count == 0)
        {
            return false;
        }
        let mut i = 0;
        while i < MAX_PATHS {
            if let Some(hist_i) = self.paths[i] {
                if !hist_i.invariant() {
                    return false;
                }
                let mut j = i + 1;
                while j < MAX_PATHS {
                    if matches!(self.paths[j], Some(hist_j) if hist_i.path_id == hist_j.path_id) {
                        return false;
                    }
                    j += 1;
                }
            }
            i += 1;
        }
        true
    }

    pub fn observe(&mut self, step: SpinStep<Id>) -> Option<SpinVerdict> {
        match step {
            SpinStep::UserInput => {
                *self = Self::new();
                None
            }
            SpinStep::ToolCall {
                tool_id,
                target_fingerprint,
                kind,
                outcome,
            } => match outcome {
                ToolCallOutcome::DeniedByPerson | ToolCallOutcome::DeniedByPolicy => None,
                ToolCallOutcome::Succeeded => {
                    self.executed_tool_calls_since_user_input =
                        self.executed_tool_calls_since_user_input.saturating_add(1);
                    match kind {
                        ToolCallKind::NonCommandRead => {
                            if matches!(
                                self.read_streak,
                                Some(prev)
                                    if prev.tool_id == tool_id
                                        && prev.target_fingerprint == target_fingerprint
                            ) {
                                self.read_streak = None;
                            }
                            self.unproductive_burn_verdict()
                        }
                        ToolCallKind::Command => {
                            self.streak = None;
                            self.read_streak = None;
                            self.clear_oscillation_after_passing_command();
                            None
                        }
                        ToolCallKind::VerificationCommand => {
                            self.streak = None;
                            self.read_streak = None;
                            self.passing_verifications_since_user_input = self
                                .passing_verifications_since_user_input
                                .saturating_add(1);
                            self.clear_oscillation_after_passing_command();
                            None
                        }
                        ToolCallKind::Action => {
                            self.streak = None;
                            self.read_streak = None;
                            self.unproductive_burn_verdict()
                        }
                    }
                }
                ToolCallOutcome::ExecutedFault => {
                    if self.executed_tool_calls_since_user_input < u32::MAX {
                        self.executed_tool_calls_since_user_input += 1;
                        self.executed_faults_since_user_input = self
                            .executed_faults_since_user_input
                            .saturating_add(1)
                            .min(self.executed_tool_calls_since_user_input);
                    }
                    let count = if kind == ToolCallKind::NonCommandRead {
                        let next_read =
                            Self::advance_streak(self.read_streak, tool_id, target_fingerprint);
                        self.read_streak = Some(next_read);
                        next_read.count
                    } else {
                        self.read_streak = None;
                        let next_main =
                            Self::advance_streak(self.streak, tool_id, target_fingerprint);
                        self.streak = Some(next_main);
                        if matches!(
                            kind,
                            ToolCallKind::Command | ToolCallKind::VerificationCommand
                        ) {
                            self.failed_command_since_pass = true;
                        }
                        next_main.count
                    };
                    if count >= IDENTICAL_FAILURE_STREAK_THRESHOLD {
                        return Some(SpinVerdict::IdenticalFailureStreak { count });
                    }
                    if self.failed_command_since_pass {
                        let cycles = self.max_oscillation_cycles();
                        if cycles >= 1 {
                            return Some(SpinVerdict::EditRevertOscillation { cycles });
                        }
                    }
                    self.unproductive_burn_verdict()
                }
            },
            SpinStep::FileEdit {
                path_id,
                before_blob,
                after_blob,
            } => {
                self.executed_tool_calls_since_user_input =
                    self.executed_tool_calls_since_user_input.saturating_add(1);
                self.streak = None;
                self.read_streak = None;
                let slot = self.find_or_allocate_path_slot(path_id);
                let mut history = self.paths[slot].unwrap_or_else(|| PathEditHistory::new(path_id));
                if let Some(before) = before_blob {
                    history.record_blob(before);
                }
                history.record_blob(after_blob);
                let cycles = history.oscillation_cycles();
                self.paths[slot] = Some(history);
                if self.failed_command_since_pass && cycles >= 1 {
                    return Some(SpinVerdict::EditRevertOscillation { cycles });
                }
                self.unproductive_burn_verdict()
            }
            SpinStep::ContextUsage(usage) => {
                self.context_usage = usage;
                self.unproductive_burn_verdict()
            }
        }
    }

    fn advance_streak(
        current: Option<FailureStreak<Id>>,
        tool_id: Id,
        target_fingerprint: Id,
    ) -> FailureStreak<Id> {
        let count = match current {
            Some(prev)
                if prev.tool_id == tool_id && prev.target_fingerprint == target_fingerprint =>
            {
                prev.count.saturating_add(1)
            }
            _ => 1,
        };
        FailureStreak {
            tool_id,
            target_fingerprint,
            count,
        }
    }

    fn find_or_allocate_path_slot(&mut self, path_id: Id) -> usize {
        let (mut first_empty, mut idx) = (None, 0);
        while idx < MAX_PATHS {
            match self.paths[idx] {
                Some(existing) if existing.path_id == path_id => return idx,
                None if first_empty.is_none() => first_empty = Some(idx),
                _ => {}
            }
            idx += 1;
        }
        if let Some(empty_idx) = first_empty {
            return empty_idx;
        }
        let evicted = self.next_evict_slot;
        self.next_evict_slot = (self.next_evict_slot + 1) % MAX_PATHS;
        self.paths[evicted] = None;
        evicted
    }

    fn clear_oscillation_after_passing_command(&mut self) {
        self.failed_command_since_pass = false;
        let mut idx = 0;
        while idx < MAX_PATHS {
            if let Some(mut hist) = self.paths[idx] {
                hist.reset_after_passing_command();
                self.paths[idx] = Some(hist);
            }
            idx += 1;
        }
    }

    fn max_oscillation_cycles(&self) -> u32 {
        let (mut best, mut idx) = (0, 0);
        while idx < MAX_PATHS {
            if let Some(hist) = self.paths[idx] {
                best = best.max(hist.oscillation_cycles());
            }
            idx += 1;
        }
        best
    }

    fn unproductive_burn_verdict(&self) -> Option<SpinVerdict> {
        (self.executed_tool_calls_since_user_input >= UNPRODUCTIVE_BURN_MIN_TOOL_CALLS
            && self.executed_faults_since_user_input
                >= self.executed_tool_calls_since_user_input.div_ceil(2)
            && self.passing_verifications_since_user_input == 0
            && self.context_usage.meets_quarter_window_burn())
        .then_some(SpinVerdict::UnproductiveContextBurn)
    }
}
