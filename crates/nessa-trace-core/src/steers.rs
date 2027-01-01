//! Origin-distinguished steer and override classification and per-session folds.

/// Default maximum gap (`120_000` ms) between a person stopping a turn and sending a follow-up reprompt.
pub const DEFAULT_STOP_REPROMPT_MAX_GAP_MS: u64 = 120_000;

/// High-level origin bucket keeping human steers disjoint from agent, workflow, and automation steers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerOriginGroup {
    /// Direct person or delegated person grant (`Person | Grant`).
    Human,
    /// Another agent conversation or execution (`Agent`).
    Agent,
    /// Scheduled/triggered workflow or external event (`Workflow | Event`).
    Workflow,
    /// Decision helper, auto-pick, MCP app, plugin, nudge, or internal runtime (`DecisionHelper | AutoPick | App | Plugin | Nudge | Internal`).
    System,
}

/// Explicit steer origin corresponding to Nessa's `TurnOrigin` actors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerOriginKind {
    /// Signed-in person acting from their own device.
    Person,
    /// Person or peer acting under an issued share grant.
    Grant,
    /// Another agent thread or subagent execution.
    Agent,
    /// Automated workflow run.
    Workflow,
    /// External webhook or event trigger.
    Event,
    /// Hidden per-project decision helper agent.
    DecisionHelper,
    /// Timed easy-choice recommendation auto-pick.
    AutoPick,
    /// MCP server app invocation.
    App,
    /// Installed plugin surface.
    Plugin,
    /// Runtime nudge follow-up.
    Nudge,
    /// Internal runtime or recovery continuation.
    Internal,
}

impl SteerOriginKind {
    /// Closed list of all 11 steer origin kinds.
    pub const ALL: [Self; 11] = [
        Self::Person,
        Self::Grant,
        Self::Agent,
        Self::Workflow,
        Self::Event,
        Self::DecisionHelper,
        Self::AutoPick,
        Self::App,
        Self::Plugin,
        Self::Nudge,
        Self::Internal,
    ];

    /// True solely for human origins (`Person | Grant`), proved disjoint from non-human groups by
    /// `proof_atrace_002_steer_origin_partition_conserved`.
    #[must_use]
    pub const fn is_human(&self) -> bool {
        matches!(self, Self::Person | Self::Grant)
    }

    /// Map this explicit origin to its 4-way summary partition group.
    #[must_use]
    pub const fn group(self) -> SteerOriginGroup {
        match self {
            Self::Person | Self::Grant => SteerOriginGroup::Human,
            Self::Agent => SteerOriginGroup::Agent,
            Self::Workflow | Self::Event => SteerOriginGroup::Workflow,
            Self::DecisionHelper
            | Self::AutoPick
            | Self::App
            | Self::Plugin
            | Self::Nudge
            | Self::Internal => SteerOriginGroup::System,
        }
    }

    /// Canonical wire and SQLite storage string for this steer origin.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Grant => "grant",
            Self::Agent => "agent",
            Self::Workflow => "workflow",
            Self::Event => "event",
            Self::DecisionHelper => "decision_helper",
            Self::AutoPick => "auto_pick",
            Self::App => "app",
            Self::Plugin => "plugin",
            Self::Nudge => "nudge",
            Self::Internal => "internal",
        }
    }

    /// Parse a stored or wire steer origin string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "person" => Some(Self::Person),
            "grant" => Some(Self::Grant),
            "agent" => Some(Self::Agent),
            "workflow" => Some(Self::Workflow),
            "event" => Some(Self::Event),
            "decision_helper" => Some(Self::DecisionHelper),
            "auto_pick" => Some(Self::AutoPick),
            "app" => Some(Self::App),
            "plugin" => Some(Self::Plugin),
            "nudge" => Some(Self::Nudge),
            "internal" => Some(Self::Internal),
            _ => None,
        }
    }
}

/// Typed steer or correction signal observed during a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerSignalKind {
    /// Message injected into an already-running turn at `target_event_offset`.
    MidTurnSteer {
        /// Event offset within the running invocation at which the steer attached.
        offset: usize,
    },
    /// Prompt submitted shortly after cancelling or stopping the preceding turn.
    StopReprompt {
        /// Elapsed milliseconds between turn cancellation and the reprompt submission.
        gap_ms: u64,
    },
    /// Explicit refusal of a tool permission or app review prompt.
    PermissionDeny,
    /// Answer to a question or `OwnerAsk` that supplied custom words or rejected the recommendation.
    AskOverride {
        /// True when the answer used custom free-text words; false when a non-recommended preset option was chosen.
        own_words: bool,
    },
    /// Post-decision `"Change of plan: ..."` follow-up message (`followUpOf`).
    ChangeOfPlan,
    /// Undo or worktree revert of agent changes.
    WorkRevert,
}

impl SteerSignalKind {
    /// Canonical wire and SQLite storage string for this signal kind.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::MidTurnSteer { .. } => "mid_turn_steer",
            Self::StopReprompt { .. } => "stop_reprompt",
            Self::PermissionDeny => "permission_deny",
            Self::AskOverride { .. } => "ask_override",
            Self::ChangeOfPlan => "change_of_plan",
            Self::WorkRevert => "work_revert",
        }
    }
}

/// Classify an ask settlement into an `AskOverride` only when custom words were written or an explicit recommendation was rejected.
#[must_use]
pub const fn classify_ask_answer(
    own_words: bool,
    had_recommendation: bool,
    matched_recommendation: bool,
) -> Option<SteerSignalKind> {
    if own_words {
        Some(SteerSignalKind::AskOverride { own_words: true })
    } else if had_recommendation && !matched_recommendation {
        Some(SteerSignalKind::AskOverride { own_words: false })
    } else {
        None
    }
}

/// Classify a prompt submitted after a cancelled turn as a `StopReprompt` when within `max_gap_ms`.
#[must_use]
pub const fn classify_stop_reprompt(
    cancelled_at_ms: u64,
    reprompt_submitted_at_ms: u64,
    max_gap_ms: u64,
) -> Option<SteerSignalKind> {
    if reprompt_submitted_at_ms < cancelled_at_ms {
        return None;
    }
    let gap_ms = reprompt_submitted_at_ms - cancelled_at_ms;
    if gap_ms <= max_gap_ms {
        Some(SteerSignalKind::StopReprompt { gap_ms })
    } else {
        None
    }
}

/// Attributed steer event pairing an explicit origin with a typed steer signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteerEvent {
    /// Actor or subsystem that initiated the steer.
    pub origin: SteerOriginKind,
    /// Kind of steer or override signal.
    pub signal: SteerSignalKind,
}

/// Exact per-origin counts across all 11 `SteerOriginKind` variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteerOriginCounts {
    /// Steers sent directly by a signed-in person.
    pub person: u32,
    /// Steers sent under a delegated share grant.
    pub grant: u32,
    /// Steers sent by another agent thread or subagent execution.
    pub agent: u32,
    /// Steers sent by a workflow run.
    pub workflow: u32,
    /// Steers triggered by an external event.
    pub event: u32,
    /// Steers or returns issued by the decision helper.
    pub decision_helper: u32,
    /// Settlements issued by timed easy-choice auto-pick.
    pub auto_pick: u32,
    /// Steers sent by an MCP app.
    pub app: u32,
    /// Steers sent by a plugin.
    pub plugin: u32,
    /// Runtime nudge steers.
    pub nudge: u32,
    /// Internal runtime steers.
    pub internal: u32,
}

/// Per-signal counts separating `own_words` custom answers from `against_recommended` choice overrides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteerSignalCounts {
    /// Messages injected mid-turn (`Sent::IntoRunningTurn` / `target_event_offset`).
    pub mid_turn_steers: u32,
    /// Reprompts submitted shortly after stopping a turn.
    pub stop_reprompts: u32,
    /// Explicit tool or app permission denials.
    pub permission_denies: u32,
    /// Total ask overrides (`own_words_overrides + against_recommended_overrides`).
    pub ask_overrides: u32,
    /// Ask answers written in custom free-text words (`AskOverride { own_words: true }`).
    pub own_words_overrides: u32,
    /// Preset option picks that rejected the agent's recommended option (`AskOverride { own_words: false }`).
    pub against_recommended_overrides: u32,
    /// Post-settlement `"Change of plan"` follow-ups.
    pub changes_of_plan: u32,
    /// Worktree undos or reverts.
    pub work_reverts: u32,
}

impl SteerSignalCounts {
    fn record(&mut self, signal: SteerSignalKind) {
        match signal {
            SteerSignalKind::MidTurnSteer { .. } => {
                self.mid_turn_steers = self.mid_turn_steers.saturating_add(1);
            }
            SteerSignalKind::StopReprompt { .. } => {
                self.stop_reprompts = self.stop_reprompts.saturating_add(1);
            }
            SteerSignalKind::PermissionDeny => {
                self.permission_denies = self.permission_denies.saturating_add(1);
            }
            SteerSignalKind::AskOverride { own_words } => {
                self.ask_overrides = self.ask_overrides.saturating_add(1);
                if own_words {
                    self.own_words_overrides = self.own_words_overrides.saturating_add(1);
                } else {
                    self.against_recommended_overrides =
                        self.against_recommended_overrides.saturating_add(1);
                }
            }
            SteerSignalKind::ChangeOfPlan => {
                self.changes_of_plan = self.changes_of_plan.saturating_add(1);
            }
            SteerSignalKind::WorkRevert => {
                self.work_reverts = self.work_reverts.saturating_add(1);
            }
        }
    }
}

/// Session-wide origin-broken-down steer summary.
///
/// Origin and ask-override partition conservation is proved by
/// `proof_atrace_002_steer_origin_partition_conserved` and
/// `proof_atrace_002_ask_override_split_conserved`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionSteerSummary {
    /// Total steers across all origins (`human_steers + agent_steers + workflow_steers + system_steers`).
    pub total_steers: u32,
    /// Human steers (`Person + Grant`).
    pub human_steers: u32,
    /// Multi-agent steers (`Agent`).
    pub agent_steers: u32,
    /// Workflow and external event steers (`Workflow + Event`).
    pub workflow_steers: u32,
    /// Helper, auto-pick, app, plugin, nudge, and internal steers.
    pub system_steers: u32,
    /// Individual counts for each of the 11 `SteerOriginKind` variants.
    pub by_origin: SteerOriginCounts,
    /// Per-signal breakdown across all origins.
    pub signals: SteerSignalCounts,
    /// Per-signal breakdown restricted strictly to human origins (`origin.is_human()`).
    pub human_signals: SteerSignalCounts,
}

impl SessionSteerSummary {
    /// Check origin-group and ask-override partition invariants.
    #[must_use]
    pub fn holds_partition(&self) -> bool {
        let human = u64::from(self.by_origin.person) + u64::from(self.by_origin.grant);
        let agent = u64::from(self.by_origin.agent);
        let workflow = u64::from(self.by_origin.workflow) + u64::from(self.by_origin.event);
        let system = u64::from(self.by_origin.decision_helper)
            + u64::from(self.by_origin.auto_pick)
            + u64::from(self.by_origin.app)
            + u64::from(self.by_origin.plugin)
            + u64::from(self.by_origin.nudge)
            + u64::from(self.by_origin.internal);
        let total = human + agent + workflow + system;
        let ask_split = u64::from(self.signals.own_words_overrides)
            + u64::from(self.signals.against_recommended_overrides);
        let human_ask_split = u64::from(self.human_signals.own_words_overrides)
            + u64::from(self.human_signals.against_recommended_overrides);

        human == u64::from(self.human_steers)
            && agent == u64::from(self.agent_steers)
            && workflow == u64::from(self.workflow_steers)
            && system == u64::from(self.system_steers)
            && total == u64::from(self.total_steers)
            && ask_split == u64::from(self.signals.ask_overrides)
            && human_ask_split == u64::from(self.human_signals.ask_overrides)
    }
}

/// Incremental `O(1)`-space accumulator for origin-distinguished steer events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SteerAccumulator {
    summary: SessionSteerSummary,
}

impl SteerAccumulator {
    /// Construct an empty steer accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            summary: SessionSteerSummary {
                total_steers: 0,
                human_steers: 0,
                agent_steers: 0,
                workflow_steers: 0,
                system_steers: 0,
                by_origin: SteerOriginCounts {
                    person: 0,
                    grant: 0,
                    agent: 0,
                    workflow: 0,
                    event: 0,
                    decision_helper: 0,
                    auto_pick: 0,
                    app: 0,
                    plugin: 0,
                    nudge: 0,
                    internal: 0,
                },
                signals: SteerSignalCounts {
                    mid_turn_steers: 0,
                    stop_reprompts: 0,
                    permission_denies: 0,
                    ask_overrides: 0,
                    own_words_overrides: 0,
                    against_recommended_overrides: 0,
                    changes_of_plan: 0,
                    work_reverts: 0,
                },
                human_signals: SteerSignalCounts {
                    mid_turn_steers: 0,
                    stop_reprompts: 0,
                    permission_denies: 0,
                    ask_overrides: 0,
                    own_words_overrides: 0,
                    against_recommended_overrides: 0,
                    changes_of_plan: 0,
                    work_reverts: 0,
                },
            },
        }
    }

    /// Record one attributed steer event (`O(1)`).
    pub fn record(&mut self, event: SteerEvent) {
        self.summary.total_steers = self.summary.total_steers.saturating_add(1);
        match event.origin.group() {
            SteerOriginGroup::Human => {
                self.summary.human_steers = self.summary.human_steers.saturating_add(1);
            }
            SteerOriginGroup::Agent => {
                self.summary.agent_steers = self.summary.agent_steers.saturating_add(1);
            }
            SteerOriginGroup::Workflow => {
                self.summary.workflow_steers = self.summary.workflow_steers.saturating_add(1);
            }
            SteerOriginGroup::System => {
                self.summary.system_steers = self.summary.system_steers.saturating_add(1);
            }
        }
        match event.origin {
            SteerOriginKind::Person => {
                self.summary.by_origin.person = self.summary.by_origin.person.saturating_add(1);
            }
            SteerOriginKind::Grant => {
                self.summary.by_origin.grant = self.summary.by_origin.grant.saturating_add(1);
            }
            SteerOriginKind::Agent => {
                self.summary.by_origin.agent = self.summary.by_origin.agent.saturating_add(1);
            }
            SteerOriginKind::Workflow => {
                self.summary.by_origin.workflow = self.summary.by_origin.workflow.saturating_add(1);
            }
            SteerOriginKind::Event => {
                self.summary.by_origin.event = self.summary.by_origin.event.saturating_add(1);
            }
            SteerOriginKind::DecisionHelper => {
                self.summary.by_origin.decision_helper =
                    self.summary.by_origin.decision_helper.saturating_add(1);
            }
            SteerOriginKind::AutoPick => {
                self.summary.by_origin.auto_pick =
                    self.summary.by_origin.auto_pick.saturating_add(1);
            }
            SteerOriginKind::App => {
                self.summary.by_origin.app = self.summary.by_origin.app.saturating_add(1);
            }
            SteerOriginKind::Plugin => {
                self.summary.by_origin.plugin = self.summary.by_origin.plugin.saturating_add(1);
            }
            SteerOriginKind::Nudge => {
                self.summary.by_origin.nudge = self.summary.by_origin.nudge.saturating_add(1);
            }
            SteerOriginKind::Internal => {
                self.summary.by_origin.internal = self.summary.by_origin.internal.saturating_add(1);
            }
        }
        self.summary.signals.record(event.signal);
        if event.origin.is_human() {
            self.summary.human_signals.record(event.signal);
        }
    }

    /// Return the current folded `SessionSteerSummary`.
    #[must_use]
    pub const fn finish(self) -> SessionSteerSummary {
        self.summary
    }
}

/// Fold a slice of attributed steer events into a `SessionSteerSummary` (`O(S)` time, `O(1)` space).
#[must_use]
pub fn fold_steers(events: &[SteerEvent]) -> SessionSteerSummary {
    let mut acc = SteerAccumulator::new();
    for &event in events {
        acc.record(event);
    }
    acc.finish()
}

#[cfg(test)]
mod tests {
    use super::{
        classify_ask_answer, classify_stop_reprompt, fold_steers, SteerEvent, SteerOriginKind,
        SteerSignalKind, DEFAULT_STOP_REPROMPT_MAX_GAP_MS,
    };

    #[test]
    fn spec_atrace_002_steer_origin_partition_conserved() {
        for kind in SteerOriginKind::ALL {
            assert_eq!(SteerOriginKind::parse(kind.as_str()), Some(kind));
            assert_eq!(
                kind.is_human(),
                matches!(kind, SteerOriginKind::Person | SteerOriginKind::Grant)
            );
        }

        let events = [
            SteerEvent {
                origin: SteerOriginKind::Person,
                signal: SteerSignalKind::MidTurnSteer { offset: 4 },
            },
            SteerEvent {
                origin: SteerOriginKind::Grant,
                signal: SteerSignalKind::PermissionDeny,
            },
            SteerEvent {
                origin: SteerOriginKind::Agent,
                signal: SteerSignalKind::MidTurnSteer { offset: 9 },
            },
            SteerEvent {
                origin: SteerOriginKind::Workflow,
                signal: SteerSignalKind::MidTurnSteer { offset: 12 },
            },
            SteerEvent {
                origin: SteerOriginKind::Event,
                signal: SteerSignalKind::MidTurnSteer { offset: 15 },
            },
            SteerEvent {
                origin: SteerOriginKind::DecisionHelper,
                signal: SteerSignalKind::AskOverride { own_words: true },
            },
            SteerEvent {
                origin: SteerOriginKind::AutoPick,
                signal: SteerSignalKind::ChangeOfPlan,
            },
            SteerEvent {
                origin: SteerOriginKind::App,
                signal: SteerSignalKind::MidTurnSteer { offset: 1 },
            },
            SteerEvent {
                origin: SteerOriginKind::Plugin,
                signal: SteerSignalKind::MidTurnSteer { offset: 2 },
            },
            SteerEvent {
                origin: SteerOriginKind::Nudge,
                signal: SteerSignalKind::MidTurnSteer { offset: 3 },
            },
            SteerEvent {
                origin: SteerOriginKind::Internal,
                signal: SteerSignalKind::WorkRevert,
            },
        ];

        let summary = fold_steers(&events);
        assert!(summary.holds_partition());
        assert_eq!(summary.total_steers, 11);
        assert_eq!(summary.human_steers, 2);
        assert_eq!(summary.agent_steers, 1);
        assert_eq!(summary.workflow_steers, 2);
        assert_eq!(summary.system_steers, 6);
        assert_eq!(summary.human_signals.mid_turn_steers, 1);
        assert_eq!(summary.human_signals.permission_denies, 1);
        assert_eq!(summary.human_signals.ask_overrides, 0);
        assert_eq!(summary.signals.ask_overrides, 1);
    }

    #[test]
    fn spec_atrace_002_ask_override_separates_own_words_from_against_recommended() {
        assert_eq!(classify_ask_answer(false, true, true), None);
        assert_eq!(classify_ask_answer(false, false, false), None);

        let choice_override =
            classify_ask_answer(false, true, false).expect("against recommended choice");
        let own_words_unrecommended =
            classify_ask_answer(true, false, false).expect("own words answer");
        let stop_reprompt =
            classify_stop_reprompt(10_000, 25_000, DEFAULT_STOP_REPROMPT_MAX_GAP_MS)
                .expect("within stop reprompt window");
        assert_eq!(
            classify_stop_reprompt(10_000, 200_000, DEFAULT_STOP_REPROMPT_MAX_GAP_MS),
            None
        );

        let summary = fold_steers(&[
            SteerEvent {
                origin: SteerOriginKind::Person,
                signal: choice_override,
            },
            SteerEvent {
                origin: SteerOriginKind::Person,
                signal: own_words_unrecommended,
            },
            SteerEvent {
                origin: SteerOriginKind::Person,
                signal: stop_reprompt,
            },
        ]);
        assert!(summary.holds_partition());
        assert_eq!(summary.human_steers, 3);
        assert_eq!(summary.human_signals.ask_overrides, 2);
        assert_eq!(summary.human_signals.own_words_overrides, 1);
        assert_eq!(summary.human_signals.against_recommended_overrides, 1);
        assert_eq!(summary.human_signals.stop_reprompts, 1);
    }
}
