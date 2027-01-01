//! Pure usage, cost, and per-turn observation accumulators without I/O.
#![deny(missing_docs)]

use super::ExecutionId;
use crate::agent_execution::{
    permissions::PermissionCancellationReasonView,
    tools::{ToolCallId, ToolCallUpdate, ToolOutcomeClass, ToolStatus},
};
use std::collections::HashMap;

/// Monetary cost reported by a provider for a turn's context or prompt usage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageCost {
    amount: String,
    currency: String,
}

impl UsageCost {
    /// Maximum UTF-8 byte length of a reported cost amount or currency code.
    pub const MAX_FIELD_BYTES: usize = 64;

    /// Retain `amount` and `currency` when both are non-empty, graphic ASCII,
    /// and within [`Self::MAX_FIELD_BYTES`].
    pub fn new(amount: impl Into<String>, currency: impl Into<String>) -> Option<Self> {
        let amount = amount.into();
        let currency = currency.into();
        let valid = |value: &str| {
            !value.is_empty()
                && value.len() <= Self::MAX_FIELD_BYTES
                && value.bytes().all(|byte| byte.is_ascii_graphic())
        };
        (valid(&amount) && valid(&currency)).then_some(Self { amount, currency })
    }

    /// Decimal cost amount text as reported by the provider.
    pub fn amount(&self) -> &str {
        &self.amount
    }

    /// Currency code as reported by the provider.
    pub fn currency(&self) -> &str {
        &self.currency
    }
}

/// Token counts, context occupancy, and cost observed for one settled prompt.
/// A figure the agent did not report is `None`, never an estimate, and a
/// turn that reported none has no `PromptUsage` at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptUsage {
    prompt_id: i64,
    at_ms: u64,
    input: Option<u64>,
    output: Option<u64>,
    reasoning: Option<u64>,
    cache_read: Option<u64>,
    context_used: Option<u64>,
    context_size: Option<u64>,
    cost: Option<UsageCost>,
}

impl PromptUsage {
    /// The token counts prompt `prompt_id`'s result reported when it arrived at
    /// `at_ms` (Unix milliseconds), or `None` when it reported none.
    pub fn new(
        prompt_id: i64,
        at_ms: u64,
        input: Option<u64>,
        output: Option<u64>,
        reasoning: Option<u64>,
        cache_read: Option<u64>,
    ) -> Option<Self> {
        Self::from_parts(
            prompt_id, at_ms, input, output, reasoning, cache_read, None, None, None,
        )
    }

    /// Construct settled prompt usage from token counts, terminal context
    /// window occupancy, and reported monetary cost, or `None` when every
    /// figure is absent.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        prompt_id: i64,
        at_ms: u64,
        input: Option<u64>,
        output: Option<u64>,
        reasoning: Option<u64>,
        cache_read: Option<u64>,
        context_used: Option<u64>,
        context_size: Option<u64>,
        cost: Option<UsageCost>,
    ) -> Option<Self> {
        (input.is_some()
            || output.is_some()
            || reasoning.is_some()
            || cache_read.is_some()
            || context_used.is_some()
            || context_size.is_some()
            || cost.is_some())
        .then_some(Self {
            prompt_id,
            at_ms,
            input,
            output,
            reasoning,
            cache_read,
            context_used,
            context_size,
            cost,
        })
    }

    /// The prompt request this result answered.
    pub fn prompt_id(&self) -> i64 {
        self.prompt_id
    }
    /// When the result arrived, in Unix milliseconds.
    pub fn at_ms(&self) -> u64 {
        self.at_ms
    }
    /// Model input tokens.
    pub fn input(&self) -> Option<u64> {
        self.input
    }
    /// Model output tokens.
    pub fn output(&self) -> Option<u64> {
        self.output
    }
    /// Reasoning tokens, when the agent counts them apart from output.
    pub fn reasoning(&self) -> Option<u64> {
        self.reasoning
    }
    /// Input tokens read from the provider's cache.
    pub fn cache_read(&self) -> Option<u64> {
        self.cache_read
    }
    /// Tokens occupying the session's context window on turn settlement.
    pub fn context_used(&self) -> Option<u64> {
        self.context_used
    }
    /// Session context window capacity in tokens as reported by the provider.
    pub fn context_size(&self) -> Option<u64> {
        self.context_size
    }
    /// Monetary cost reported by the provider for this session or turn.
    pub fn cost(&self) -> Option<&UsageCost> {
        self.cost.as_ref()
    }
}

/// Token and context figures a harness reported. Absent fields were not reported.
///
/// `context_used` and `context_size` are the ACP `usage_update` occupancy
/// figures. They are not model input or output tokens, and the recorder does
/// not store them as `gen_ai.usage.*`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReportedUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_tokens: Option<u64>,
    cache_read_tokens: Option<u64>,
    context_used: Option<u64>,
    context_size: Option<u64>,
    cost_amount: Option<String>,
    cost_currency: Option<String>,
}

impl ReportedUsage {
    /// No figures.
    pub fn new() -> Self {
        Self::default()
    }
    /// Model input tokens the harness reported for a call or a turn.
    pub fn with_input_tokens(mut self, tokens: u64) -> Self {
        self.input_tokens = Some(tokens);
        self
    }
    /// Model output tokens the harness reported for a call or a turn.
    pub fn with_output_tokens(mut self, tokens: u64) -> Self {
        self.output_tokens = Some(tokens);
        self
    }
    /// Reasoning tokens, when the harness separates them from output tokens.
    pub fn with_reasoning_tokens(mut self, tokens: u64) -> Self {
        self.reasoning_tokens = Some(tokens);
        self
    }
    /// Input tokens served from a provider cache, when the harness reports them.
    pub fn with_cache_read_tokens(mut self, tokens: u64) -> Self {
        self.cache_read_tokens = Some(tokens);
        self
    }
    /// Tokens currently occupying the session context window.
    pub fn with_context_used(mut self, tokens: u64) -> Self {
        self.context_used = Some(tokens);
        self
    }
    /// Context window size in tokens.
    pub fn with_context_size(mut self, tokens: u64) -> Self {
        self.context_size = Some(tokens);
        self
    }
    /// Cumulative session cost amount, as the harness spelled the number.
    pub fn with_cost(mut self, amount: impl Into<String>, currency: impl Into<String>) -> Self {
        self.cost_amount = Some(amount.into());
        self.cost_currency = Some(currency.into());
        self
    }
    #[doc(hidden)]
    pub fn input_tokens(&self) -> Option<u64> {
        self.input_tokens
    }
    #[doc(hidden)]
    pub fn output_tokens(&self) -> Option<u64> {
        self.output_tokens
    }
    #[doc(hidden)]
    pub fn reasoning_tokens(&self) -> Option<u64> {
        self.reasoning_tokens
    }
    #[doc(hidden)]
    pub fn cache_read_tokens(&self) -> Option<u64> {
        self.cache_read_tokens
    }
    #[doc(hidden)]
    pub fn context_used(&self) -> Option<u64> {
        self.context_used
    }
    #[doc(hidden)]
    pub fn context_size(&self) -> Option<u64> {
        self.context_size
    }
    #[doc(hidden)]
    pub fn cost_amount(&self) -> Option<&str> {
        self.cost_amount.as_deref()
    }
    #[doc(hidden)]
    pub fn cost_currency(&self) -> Option<&str> {
        self.cost_currency.as_deref()
    }
    /// `self` with every figure `next` actually carries. Figures `next` omits stay.
    #[doc(hidden)]
    pub fn merged(mut self, next: Self) -> Self {
        if next.input_tokens.is_some() {
            self.input_tokens = next.input_tokens;
        }
        if next.output_tokens.is_some() {
            self.output_tokens = next.output_tokens;
        }
        if next.reasoning_tokens.is_some() {
            self.reasoning_tokens = next.reasoning_tokens;
        }
        if next.cache_read_tokens.is_some() {
            self.cache_read_tokens = next.cache_read_tokens;
        }
        if next.context_used.is_some() {
            self.context_used = next.context_used;
        }
        if next.context_size.is_some() {
            self.context_size = next.context_size;
        }
        if next.cost_amount.is_some() {
            self.cost_amount = next.cost_amount;
        }
        if next.cost_currency.is_some() {
            self.cost_currency = next.cost_currency;
        }
        self
    }
}

/// Accumulates `usage_update` notifications during one turn so context window
/// occupancy, session cost, and fallback token counts survive turn settlement.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    reasoning_tokens: Option<u64>,
    cache_read_tokens: Option<u64>,
    context_used: Option<u64>,
    context_size: Option<u64>,
    cost: Option<UsageCost>,
}

impl TurnUsage {
    /// Empty turn usage accumulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fold one `usage_update` notification into this turn's running figures.
    pub fn observe(&mut self, reported: &ReportedUsage) {
        if let Some(tokens) = reported.input_tokens() {
            self.input_tokens = Some(self.input_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = reported.output_tokens() {
            self.output_tokens = Some(self.output_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = reported.reasoning_tokens() {
            self.reasoning_tokens = Some(self.reasoning_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(tokens) = reported.cache_read_tokens() {
            self.cache_read_tokens =
                Some(self.cache_read_tokens.unwrap_or(0).saturating_add(tokens));
        }
        if let Some(used) = reported.context_used() {
            self.context_used = Some(used);
        }
        if let Some(size) = reported.context_size() {
            self.context_size = Some(size);
        }
        if let (Some(amount), Some(currency)) = (reported.cost_amount(), reported.cost_currency()) {
            if let Some(cost) = UsageCost::new(amount, currency) {
                self.cost = Some(cost);
            }
        }
    }

    /// Settle accumulated figures with an optional final prompt reply.
    pub fn settle(
        self,
        prompt_id: i64,
        at_ms: u64,
        reply: Option<&ReportedUsage>,
    ) -> Option<PromptUsage> {
        let reply_cost =
            reply.and_then(
                |reported| match (reported.cost_amount(), reported.cost_currency()) {
                    (Some(amount), Some(currency)) => UsageCost::new(amount, currency),
                    _ => None,
                },
            );
        PromptUsage::from_parts(
            prompt_id,
            at_ms,
            reply
                .and_then(ReportedUsage::input_tokens)
                .or(self.input_tokens),
            reply
                .and_then(ReportedUsage::output_tokens)
                .or(self.output_tokens),
            reply
                .and_then(ReportedUsage::reasoning_tokens)
                .or(self.reasoning_tokens),
            reply
                .and_then(ReportedUsage::cache_read_tokens)
                .or(self.cache_read_tokens),
            reply
                .and_then(ReportedUsage::context_used)
                .or(self.context_used),
            reply
                .and_then(ReportedUsage::context_size)
                .or(self.context_size),
            reply_cost.or(self.cost),
        )
    }
}

/// Per-turn usage and tool-outcome correlation state for an execution worker.
#[doc(hidden)]
pub struct TurnObservations {
    usage: TurnUsage,
    accept_early_usage: bool,
    tool_decisions: HashMap<ToolCallId, ToolOutcomeClass>,
}

impl Default for TurnObservations {
    fn default() -> Self {
        Self {
            usage: TurnUsage::new(),
            accept_early_usage: true,
            tool_decisions: HashMap::new(),
        }
    }
}

impl TurnObservations {
    /// Open the pre-turn window for early `usage_update` notifications.
    pub fn accept_before_turn(&mut self) {
        self.accept_early_usage = true;
    }

    /// Close the pre-turn window and discard any held usage if no turn started.
    pub fn release_before_turn(&mut self, active: bool) {
        if !active {
            self.usage = TurnUsage::new();
            self.accept_early_usage = false;
        }
    }

    /// Reset per-turn tool decision correlations when a new turn begins.
    pub fn begin_turn(&mut self) {
        self.tool_decisions.clear();
    }

    /// Clear held usage when sending the prompt frame fails.
    pub fn abort_dispatch(&mut self) {
        self.usage = TurnUsage::new();
        self.accept_early_usage = false;
    }

    /// Record a `usage_update` notification when this turn is active or accepting early usage.
    pub fn observe_usage(&mut self, active: bool, reported: &ReportedUsage) {
        if active || self.accept_early_usage {
            self.usage.observe(reported);
        }
    }

    /// Take accumulated `TurnUsage` and close the early-usage window.
    pub fn take_usage(&mut self) -> TurnUsage {
        self.accept_early_usage = false;
        std::mem::take(&mut self.usage)
    }

    /// Record a governance decision for `tool_id` bounded by `max_tools`.
    pub fn note_decision(
        &mut self,
        tool_id: ToolCallId,
        outcome: ToolOutcomeClass,
        max_tools: usize,
    ) {
        if self.tool_decisions.len() < max_tools {
            self.tool_decisions.insert(tool_id, outcome);
        }
    }

    /// Record a client-originated permission cancellation reason for `tool_id`.
    pub fn note_client_cancellation(
        &mut self,
        tool_id: ToolCallId,
        reason: Option<PermissionCancellationReasonView<'_>>,
        max_tools: usize,
    ) {
        let outcome = match reason {
            Some(PermissionCancellationReasonView::PolicyRefusal) => {
                ToolOutcomeClass::DeniedByPolicy
            }
            Some(PermissionCancellationReasonView::Custom(_)) => ToolOutcomeClass::DeniedByPerson,
            _ => ToolOutcomeClass::CancelledByStop,
        };
        self.note_decision(tool_id, outcome, max_tools);
    }

    /// Attach the classified terminal [`ToolOutcomeClass`] to a finished tool update.
    pub fn classify_terminal_tool(
        &mut self,
        execution_id: &ExecutionId,
        turn_cancel_requested: Option<&ExecutionId>,
        stopping: bool,
        tool: ToolCallUpdate,
    ) -> ToolCallUpdate {
        match tool.status() {
            Some(ToolStatus::Failed) => {
                if let Some(decision) = self.tool_decisions.remove(tool.id()) {
                    return tool.with_outcome_class(decision);
                }
                if tool.outcome_class().is_some() {
                    return tool;
                }
                if turn_cancel_requested == Some(execution_id) || stopping {
                    return tool.with_outcome_class(ToolOutcomeClass::CancelledByStop);
                }
                tool.with_outcome_class(ToolOutcomeClass::ProviderToolError)
            }
            Some(ToolStatus::Completed) => {
                self.tool_decisions.remove(tool.id());
                if tool.outcome_class().is_some() {
                    return tool;
                }
                tool.with_outcome_class(ToolOutcomeClass::Ok)
            }
            _ => tool,
        }
    }
}
