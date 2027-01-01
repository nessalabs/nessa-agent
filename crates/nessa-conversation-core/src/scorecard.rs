//! Pure Scorecard domain vocabulary, steer and rule-use store contracts, and Cedar policy port.

/// Classification of a course-correction steer recorded on a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SteerKind {
    /// Mid-turn or queued steering message redirected the agent.
    Steered,
    /// Explicit stop cancelled an active turn.
    Stopped,
    /// Explicit human denial refused a permission review.
    Refused,
    /// Person chose a non-recommended answer or custom reply on an `ask_owner` decision.
    OtherAnswer,
    /// Person requested changes (`Rethink:` / `Returned`) on a proposed plan or decision.
    ChangedPlan,
    /// Person reverted files or workspace changes made by a turn.
    Undone,
}

impl SteerKind {
    /// Every supported steer kind in canonical order.
    pub const ALL: [Self; 6] = [
        Self::Steered,
        Self::Stopped,
        Self::Refused,
        Self::OtherAnswer,
        Self::ChangedPlan,
        Self::Undone,
    ];

    /// Canonical wire and storage string for this steer kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Steered => "steered",
            Self::Stopped => "stopped",
            Self::Refused => "refused",
            Self::OtherAnswer => "other_answer",
            Self::ChangedPlan => "changed_plan",
            Self::Undone => "undone",
        }
    }

    /// Parse a wire or storage steer kind string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "steered" => Some(Self::Steered),
            "stopped" => Some(Self::Stopped),
            "refused" => Some(Self::Refused),
            "other_answer" => Some(Self::OtherAnswer),
            "changed_plan" => Some(Self::ChangedPlan),
            "undone" => Some(Self::Undone),
            _ => None,
        }
    }
}

/// Whether a recorded rule usage followed a confirmed project rule or corrected a violation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleUseState {
    /// Turn or decision explicitly cited and followed the rule.
    Followed,
    /// Person or helper corrected the agent against the rule.
    Corrected,
}

impl RuleUseState {
    /// Every rule-use state in canonical order.
    pub const ALL: [Self; 2] = [Self::Followed, Self::Corrected];

    /// Canonical wire and storage string for this rule-use state.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Followed => "followed",
            Self::Corrected => "corrected",
        }
    }

    /// Parse a wire or storage rule-use state string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "followed" => Some(Self::Followed),
            "corrected" => Some(Self::Corrected),
            _ => None,
        }
    }
}

/// Evidence channel that produced a `project_rule_uses` row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleUseRecordSource {
    /// Settled assistant turn trailing `[nessa-rules: ...]` citation.
    Turn,
    /// `ask_owner` assumption `basedOnRule` citation or owner override.
    AskOwner,
    /// Decision helper note or rule-linked screening return.
    Helper,
    /// Explicit steer linked to a rule.
    Steer,
}

impl RuleUseRecordSource {
    /// Every rule-use source in canonical order.
    pub const ALL: [Self; 4] = [Self::Turn, Self::AskOwner, Self::Helper, Self::Steer];

    /// Canonical wire and storage string for this rule-use source.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::AskOwner => "ask_owner",
            Self::Helper => "helper",
            Self::Steer => "steer",
        }
    }

    /// Parse a wire or storage rule-use source string.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "turn" => Some(Self::Turn),
            "ask_owner" => Some(Self::AskOwner),
            "helper" => Some(Self::Helper),
            "steer" => Some(Self::Steer),
            _ => None,
        }
    }
}

/// Durable row stored in `conversation_steers`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSteer {
    /// Stable primary key of the steer event.
    pub steer_id: String,
    /// Owning organization identifier.
    pub org_id: String,
    /// Project (channel) identifier (`"default"` when ungrouped).
    pub project_id: String,
    /// Owning principal or group identifier of the conversation.
    pub owner_id: String,
    /// Conversation identifier where the steer occurred.
    pub conversation_id: String,
    /// Display title of the conversation at capture or latest title update.
    pub chat_title: String,
    /// Execution identifier of the turn associated with the steer.
    pub turn_id: String,
    /// 1-based user-facing turn number (`0` only for pre-first-turn actions).
    pub turn_number: u64,
    /// Classification of the steer.
    pub kind: SteerKind,
    /// Validated `SteerOriginKind` wire string (`"person"`, `"grant"`, `"agent"`, etc.).
    pub origin_kind: String,
    /// Optional structured provenance detail (e.g. source thread, workflow, device, or app).
    pub origin_detail: Option<String>,
    /// Person's or caller's explicit words, when provided.
    pub words: Option<String>,
    /// Context summary of what the agent was doing before the steer.
    pub before_text: String,
    /// Specific tool command, path, or choice targeted by the steer.
    pub target_text: Option<String>,
    /// Summary of what happened after the steer took effect.
    pub after_text: Option<String>,
    /// Unix timestamp in milliseconds when the steer occurred.
    pub at_ms: u64,
    /// Unix timestamp in milliseconds when the steer was sent to a new agent chat.
    pub sent_at_ms: Option<u64>,
    /// Unix timestamp in milliseconds when an evaluation consumed this steer.
    pub evaluated_at_ms: Option<u64>,
}

/// Scope selector for querying `conversation_steers`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SteerPlaceFilter {
    /// Steers recorded on one specific conversation.
    Chat {
        /// Target conversation identifier.
        conversation_id: String,
    },
    /// Steers recorded across conversations in one project.
    Project {
        /// Target project (channel) identifier.
        project_id: String,
    },
    /// Steers recorded across all conversations owned by the caller in the organization.
    Everywhere,
}

/// Kind filter for querying `conversation_steers`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerKindFilter {
    /// Return steers of every [`SteerKind`].
    Any,
    /// Return only steers matching this specific [`SteerKind`].
    Specific(SteerKind),
}

/// Origin filter for querying `conversation_steers`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SteerOriginFilter {
    /// Return steers of every origin (`person`, `grant`, `agent`, `workflow`, etc.).
    Any,
    /// Return only human-originated steers (`person` and `grant`).
    HumanOnly,
    /// Return only steers matching one specific `SteerOriginKind` string.
    Specific(String),
}

/// Cursor-paginated query parameters for `conversation_steers`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SteerAskQuery {
    /// Organization boundary for the query.
    pub org_id: String,
    /// Caller/catalogue owner identifier (used for `Everywhere` and personal `"default"` project scoping).
    pub owner_id: String,
    /// Scope filter (`Chat`, `Project`, or `Everywhere`).
    pub place: SteerPlaceFilter,
    /// Steer kind filter.
    pub kind: SteerKindFilter,
    /// Steer origin filter.
    pub origin: SteerOriginFilter,
    /// Optional lower timestamp bound (`at_ms >= since_ms`); `None` means unbounded in time.
    pub since_ms: Option<u64>,
    /// When `true`, include only steers with `sent_at_ms IS NULL`.
    pub unsent_only: bool,
    /// Optional opaque cursor (`steer_id` of the last item from the previous page).
    pub after_cursor: Option<String>,
    /// Maximum number of steer rows to return in this page.
    pub limit: usize,
}

/// Outcome of a cursor-paginated `conversation_steers` query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SteerPageResult {
    /// Matching page of steers newest-first, plus remaining `(left, cursor)` if more rows follow.
    Page {
        /// Page items ordered by `(at_ms DESC, steer_id DESC)`.
        items: Vec<StoredSteer>,
        /// Remaining count and opaque cursor when further rows match after `items`.
        more: Option<(usize, String)>,
    },
    /// Supplied `after_cursor` no longer exists in the filtered steer list.
    Moved,
}

/// Durable idempotency record in `steer_send_requests`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredSteerSendRequest {
    /// Client-supplied idempotency key.
    pub request_id: String,
    /// Organization identifier.
    pub org_id: String,
    /// Principal or owner identifier that issued `sendSteers`.
    pub owner_id: String,
    /// Conversation identifier started by this send request.
    pub started_conversation_id: String,
    /// Unix timestamp in milliseconds when the request committed.
    pub created_at_ms: u64,
}

/// Atomic commit outcome of [`ScorecardStore::mark_steers_sent`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkSteersSentResult {
    /// First commit for `(org_id, owner_id, request_id)`; records the started chat and marks steers sent.
    Recorded {
        /// Started conversation identifier committed for this `request_id`.
        started_conversation_id: String,
        /// Number of `conversation_steers` rows updated with `sent_at_ms`.
        updated_count: usize,
    },
    /// Duplicate `(org_id, owner_id, request_id)` found; returns the original started conversation unchanged.
    Existing {
        /// Original started conversation identifier from the prior commit.
        started_conversation_id: String,
        /// Timestamp of the original commit.
        created_at_ms: u64,
    },
}

/// Durable row stored in `project_rule_uses`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRuleUse {
    /// Stable primary key of the rule-use observation.
    pub use_id: String,
    /// Owning organization identifier.
    pub org_id: String,
    /// Project (channel) identifier.
    pub project_id: String,
    /// Conversation identifier where the rule was cited or corrected.
    pub conversation_id: String,
    /// 1-based user-facing turn number (`0` only when pre-turn).
    pub turn_number: u64,
    /// Execution identifier of the turn.
    pub turn_id: String,
    /// Optional tool call identifier when tied to a specific tool call.
    pub tool_call_id: Option<String>,
    /// Cited or corrected project rule identifier.
    pub rule_id: String,
    /// Cited or active rule revision (`>= 1`).
    pub rule_rev: u64,
    /// Whether the rule was `Followed` or `Corrected`.
    pub state: RuleUseState,
    /// Evidence channel (`Turn`, `AskOwner`, `Helper`, or `Steer`).
    pub source: RuleUseRecordSource,
    /// Human-readable summary note for the rule usage drawer.
    pub note: String,
    /// Unix timestamp in milliseconds when recorded.
    pub at_ms: u64,
}

/// Typed failure returned by [`ScorecardStore`] implementations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScorecardStoreError {
    /// Input failed domain validation (e.g. unknown `origin_kind`, `rule_rev == 0`, or timestamp overflow).
    InvalidInput(String),
    /// Underlying database or storage operation failed.
    Storage(String),
}

/// Persistence port for `conversation_steers`, `steer_send_requests`, and `project_rule_uses`.
pub trait ScorecardStore: Send + Sync {
    /// Idempotently insert or update one [`StoredSteer`] keyed by `steer_id`.
    fn upsert_steer(&self, steer: &StoredSteer) -> Result<(), ScorecardStoreError>;

    /// Update `words` and/or `after_text` on an existing steer by `steer_id`.
    fn update_steer_after_text(
        &self,
        steer_id: &str,
        words: Option<&str>,
        after_text: Option<&str>,
    ) -> Result<bool, ScorecardStoreError>;

    /// Attach follow-up `words` and `after_text` to the most recent `stopped` steer lacking `after_text`.
    fn update_latest_unanswered_stop_steer(
        &self,
        conversation_id: &str,
        words: Option<&str>,
        after_text: &str,
    ) -> Result<bool, ScorecardStoreError>;

    /// Refresh `chat_title` across all steers belonging to `conversation_id`.
    fn update_steers_chat_title(
        &self,
        conversation_id: &str,
        chat_title: &str,
    ) -> Result<usize, ScorecardStoreError>;

    /// Execute a cursor-paginated steer query matching `query`.
    fn query_steers(&self, query: &SteerAskQuery) -> Result<SteerPageResult, ScorecardStoreError>;

    /// Load steers matching `steer_ids` within `org_id`, preserving newest-first order.
    fn get_steers_by_ids(
        &self,
        org_id: &str,
        steer_ids: &[String],
    ) -> Result<Vec<StoredSteer>, ScorecardStoreError>;

    /// Count all steers recorded for `conversation_id` in `org_id`.
    fn count_conversation_steers(
        &self,
        org_id: &str,
        conversation_id: &str,
    ) -> Result<u64, ScorecardStoreError>;

    /// Look up a previously committed `steer_send_requests` row for `(org_id, owner_id, request_id)`.
    fn find_steer_send_request(
        &self,
        org_id: &str,
        owner_id: &str,
        request_id: &str,
    ) -> Result<Option<StoredSteerSendRequest>, ScorecardStoreError>;

    /// Atomically record `(org_id, owner_id, request_id) -> started_conversation_id` and stamp `sent_at_ms`.
    fn mark_steers_sent(
        &self,
        org_id: &str,
        owner_id: &str,
        request_id: &str,
        started_conversation_id: &str,
        steer_ids: &[String],
        sent_at_ms: u64,
    ) -> Result<MarkSteersSentResult, ScorecardStoreError>;

    /// Stamp `evaluated_at_ms` on `steer_ids` within `org_id`.
    fn mark_steers_evaluated(
        &self,
        org_id: &str,
        steer_ids: &[String],
        evaluated_at_ms: u64,
    ) -> Result<usize, ScorecardStoreError>;

    /// Idempotently insert or update one [`StoredRuleUse`] keyed by `use_id`.
    fn upsert_rule_use(&self, rule_use: &StoredRuleUse) -> Result<(), ScorecardStoreError>;

    /// List all rule uses recorded on `conversation_id` in `org_id` ordered by `(at_ms ASC, use_id ASC)`.
    fn list_conversation_rule_uses(
        &self,
        org_id: &str,
        conversation_id: &str,
    ) -> Result<Vec<StoredRuleUse>, ScorecardStoreError>;

    /// List rule uses recorded in `(org_id, project_id)`, optionally filtered to `rule_id`.
    fn list_project_rule_uses(
        &self,
        org_id: &str,
        project_id: &str,
        rule_id: Option<&str>,
    ) -> Result<Vec<StoredRuleUse>, ScorecardStoreError>;
}

/// Cedar action identifier for Scorecard reads and steer sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScorecardAction {
    /// Read chat scorecard overview (`sessions.scorecardOverview`).
    Overview,
    /// Read chat tool groups (`sessions.scorecardTools` / `sessions.scorecardMoreTools`).
    Tools,
    /// Read chat tool runs (`sessions.scorecardRuns` / `sessions.scorecardMoreRuns`).
    Runs,
    /// Read chat rule usage (`sessions.scorecardRules`).
    Rules,
    /// Read steers scoped to a single chat (`place == "chat"`).
    SteersChat,
    /// Read steers scoped to a project (`place == "project"`).
    SteersProject,
    /// Read steers across all chats owned by the caller (`place == "everywhere"`).
    SteersEverywhere,
    /// Start a new chat from picked steers and mark them sent (`sessions.scorecardSendSteers`).
    SendSteers,
}

impl ScorecardAction {
    /// Every Scorecard Cedar action.
    pub const ALL: [Self; 8] = [
        Self::Overview,
        Self::Tools,
        Self::Runs,
        Self::Rules,
        Self::SteersChat,
        Self::SteersProject,
        Self::SteersEverywhere,
        Self::SendSteers,
    ];

    /// Cedar `NessaScorecard::Action` entity identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overview => "scorecard.overview",
            Self::Tools => "scorecard.tools",
            Self::Runs => "scorecard.runs",
            Self::Rules => "scorecard.rules",
            Self::SteersChat => "scorecard.steers.chat",
            Self::SteersProject => "scorecard.steers.project",
            Self::SteersEverywhere => "scorecard.steers.everywhere",
            Self::SendSteers => "scorecard.send_steers",
        }
    }
}

/// Principal classification supplied to [`ScorecardPolicyEvaluator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScorecardCallerKind {
    /// Authenticated human principal.
    Person,
    /// Paired or link share-grant reader on a conversation.
    GrantReader,
    /// Installed app / extension credential acting on behalf of an owner.
    App,
    /// Standard agent turn execution.
    AgentTurn,
    /// Decision-helper turn execution.
    Helper,
}

impl ScorecardCallerKind {
    /// Cedar wire string for this caller kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::GrantReader => "grant_reader",
            Self::App => "app",
            Self::AgentTurn => "agent_turn",
            Self::Helper => "helper",
        }
    }
}

/// Owner kind (`person` or `group`) for a conversation or project channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScorecardOwnerKind {
    /// Individual person owner.
    Person,
    /// Group owner.
    Group,
}

impl ScorecardOwnerKind {
    /// Cedar wire string for this owner kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Group => "group",
        }
    }
}

/// Steer origin scope passed as context to `scorecard.send_steers`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScorecardSendPlace {
    /// Steers picked from the current chat.
    Chat,
    /// Steers picked from the current project.
    Project,
    /// Steers picked from everywhere across the caller's chats.
    Everywhere,
}

impl ScorecardSendPlace {
    /// Cedar wire string for this send place.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Project => "project",
            Self::Everywhere => "everywhere",
        }
    }
}

/// Facts evaluated by Cedar for a Scorecard read or `sendSteers` operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScorecardAccessFacts {
    /// Principal identifier of the caller.
    pub caller_id: String,
    /// Organization of the caller.
    pub caller_organization: String,
    /// App namespace of the caller (`"nessa"` by default).
    pub caller_app_namespace: String,
    /// Principal kind of the caller.
    pub caller_kind: ScorecardCallerKind,
    /// Group identifiers of which the caller is a member.
    pub member_groups: Vec<String>,
    /// Share-grant capabilities held on the target conversation (e.g. `"read"`, `"comment"`, `"drive"`).
    pub grant_capabilities: Vec<String>,
    /// Binding owner of the share grant when `caller_kind == GrantReader`.
    pub grant_binding_owner: Option<String>,
    /// Owner principal for whom an app acts when `caller_kind == App`.
    pub app_acts_for: Option<String>,
    /// Rights granted to the app credential (e.g. `"sessions.read.everywhere"`).
    pub app_rights: Vec<String>,
    /// Target conversation, project, or catalogue identifier.
    pub target_id: String,
    /// Organization of the target resource.
    pub target_organization: String,
    /// App namespace of the target resource.
    pub target_app_namespace: String,
    /// Owner kind of the target conversation or catalogue.
    pub target_owner_kind: ScorecardOwnerKind,
    /// Owner identifier of the target conversation or catalogue.
    pub target_owner_id: String,
    /// Whether the target conversation has been deleted.
    pub target_deleted: bool,
    /// Whether the target conversation is a decision-helper side conversation.
    pub target_decision_helper: bool,
    /// Optional app principal for which the target conversation was created.
    pub target_made_for: Option<String>,
    /// Project channel owner kind when `SteersProject` or project-scoped `SendSteers` is evaluated.
    pub project_owner_kind: Option<ScorecardOwnerKind>,
    /// Project channel owner identifier when `SteersProject` or project-scoped `SendSteers` is evaluated.
    pub project_owner_id: Option<String>,
    /// Scope from which steers are being sent when evaluating `SendSteers`.
    pub send_place: Option<ScorecardSendPlace>,
    /// Catalogue owner identifier when `send_place == Some(Everywhere)`.
    pub catalogue_owner_id: Option<String>,
}

/// Result returned by [`ScorecardPolicyEvaluator`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScorecardPolicyDecision {
    /// Cedar permitted the action; carries sorted `@id` annotations of permitting policies.
    Allow {
        /// Sorted policy identifiers that permitted the request.
        policies: Vec<String>,
    },
    /// Cedar denied the action; carries sorted `@id` annotations of forbidding policies (empty on default-deny).
    Deny {
        /// Sorted policy identifiers that forbade the request, if any.
        policies: Vec<String>,
    },
    /// Policy evaluation could not construct valid Cedar entities/request.
    Unavailable,
}

impl ScorecardPolicyDecision {
    /// Returns `true` if and only if Cedar permitted the request.
    #[must_use]
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow { .. })
    }
}

/// Cedar policy port governing Scorecard reads (`overview`, `tools`, `runs`, `rules`, `steers`) and `sendSteers`.
pub trait ScorecardPolicyEvaluator: Send + Sync {
    /// Evaluate `action` against `facts` through the Cedar policy engine.
    fn evaluate(
        &self,
        action: ScorecardAction,
        facts: &ScorecardAccessFacts,
    ) -> ScorecardPolicyDecision;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steer_kind_round_trips_all_variants() {
        for kind in SteerKind::ALL {
            assert_eq!(SteerKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(SteerKind::parse("unknown"), None);
    }

    #[test]
    fn rule_use_state_and_source_round_trip() {
        for state in RuleUseState::ALL {
            assert_eq!(RuleUseState::parse(state.as_str()), Some(state));
        }
        assert_eq!(RuleUseState::parse(""), None);

        for source in RuleUseRecordSource::ALL {
            assert_eq!(RuleUseRecordSource::parse(source.as_str()), Some(source));
        }
        assert_eq!(RuleUseRecordSource::parse("other"), None);
    }
}
