//! Pure usage, cost, and per-turn observation accumulators without I/O.
#![deny(missing_docs)]

use super::ExecutionId;
use crate::agent_execution::{
    permissions::PermissionCancellationReasonView,
    tools::{ToolCallId, ToolCallUpdate, ToolOutcomeClass, ToolStatus},
};
use std::collections::HashMap;

/// Monetary cost reported by a provider for a turn or session's usage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageCost {
    amount: String,
    currency: String,
}

impl UsageCost {
    /// Maximum UTF-8 byte length of a reported cost amount or currency code.
    pub const MAX_FIELD_BYTES: usize = 64;
    /// Retain `amount` and `currency` when both are non-empty graphic ASCII within [`Self::MAX_FIELD_BYTES`].
    pub fn new(amount: impl Into<String>, currency: impl Into<String>) -> Option<Self> {
        let (amount, currency) = (amount.into(), currency.into());
        let ok = |v: &str| {
            !v.is_empty()
                && v.len() <= Self::MAX_FIELD_BYTES
                && v.bytes().all(|b| b.is_ascii_graphic())
        };
        (ok(&amount) && ok(&currency)).then_some(Self { amount, currency })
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
    /// Token counts reported for `prompt_id` at `at_ms`, or `None` when all four counts are absent.
    pub fn new(
        prompt_id: i64,
        at_ms: u64,
        input: Option<u64>,
        output: Option<u64>,
        reasoning: Option<u64>,
        cache_read: Option<u64>,
    ) -> Option<Self> {
        Self::from_settled(
            prompt_id,
            at_ms,
            [input, output, reasoning, cache_read],
            (None, None),
            None,
        )
    }
    /// Settled usage from `[input, output, reasoning, cache_read]`, `(context_used, context_size)`, and `cost`.
    pub fn from_settled(
        prompt_id: i64,
        at_ms: u64,
        tokens: [Option<u64>; 4],
        context: (Option<u64>, Option<u64>),
        cost: Option<UsageCost>,
    ) -> Option<Self> {
        let [input, output, reasoning, cache_read] = tokens;
        let (context_used, context_size) = context;
        (tokens.iter().any(Option::is_some)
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
    /// Return a replacement carrying terminal context window occupancy figures.
    pub fn with_context(self, context_used: Option<u64>, context_size: Option<u64>) -> Self {
        Self {
            context_used,
            context_size,
            ..self
        }
    }
    /// Return a replacement carrying reported monetary cost.
    pub fn with_cost(self, cost: UsageCost) -> Self {
        Self {
            cost: Some(cost),
            ..self
        }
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
    /// Reasoning tokens, when separated from output tokens.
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

/// Token, context, and cost figures reported by a harness frame.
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
    /// Empty reported usage with no figures set.
    pub fn new() -> Self {
        Self::default()
    }
    /// Set model input tokens reported for a call or turn.
    pub fn with_input_tokens(mut self, tokens: u64) -> Self {
        self.input_tokens = Some(tokens);
        self
    }
    /// Set model output tokens reported for a call or turn.
    pub fn with_output_tokens(mut self, tokens: u64) -> Self {
        self.output_tokens = Some(tokens);
        self
    }
    /// Set reasoning tokens, when separated from output tokens.
    pub fn with_reasoning_tokens(mut self, tokens: u64) -> Self {
        self.reasoning_tokens = Some(tokens);
        self
    }
    /// Set input tokens served from a provider cache.
    pub fn with_cache_read_tokens(mut self, tokens: u64) -> Self {
        self.cache_read_tokens = Some(tokens);
        self
    }
    /// Set tokens currently occupying the session context window.
    pub fn with_context_used(mut self, tokens: u64) -> Self {
        self.context_used = Some(tokens);
        self
    }
    /// Set context window capacity in tokens.
    pub fn with_context_size(mut self, tokens: u64) -> Self {
        self.context_size = Some(tokens);
        self
    }
    /// Set cumulative session cost amount and currency code as reported.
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
    #[doc(hidden)]
    pub fn merged(mut self, next: Self) -> Self {
        self.input_tokens = next.input_tokens.or(self.input_tokens);
        self.output_tokens = next.output_tokens.or(self.output_tokens);
        self.reasoning_tokens = next.reasoning_tokens.or(self.reasoning_tokens);
        self.cache_read_tokens = next.cache_read_tokens.or(self.cache_read_tokens);
        self.context_used = next.context_used.or(self.context_used);
        self.context_size = next.context_size.or(self.context_size);
        self.cost_amount = next.cost_amount.or(self.cost_amount);
        self.cost_currency = next.cost_currency.or(self.cost_currency);
        self
    }
}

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
    pub fn new() -> Self {
        Self::default()
    }
    pub fn observe(&mut self, reported: &ReportedUsage) {
        let add = |cur: &mut Option<u64>, delta: Option<u64>| {
            if let Some(t) = delta {
                *cur = Some(cur.unwrap_or(0).saturating_add(t));
            }
        };
        add(&mut self.input_tokens, reported.input_tokens());
        add(&mut self.output_tokens, reported.output_tokens());
        add(&mut self.reasoning_tokens, reported.reasoning_tokens());
        add(&mut self.cache_read_tokens, reported.cache_read_tokens());
        self.context_used = reported.context_used().or(self.context_used);
        self.context_size = reported.context_size().or(self.context_size);
        if let (Some(a), Some(c)) = (reported.cost_amount(), reported.cost_currency()) {
            if let Some(cost) = UsageCost::new(a, c) {
                self.cost = Some(cost);
            }
        }
    }
    pub fn settle(
        self,
        prompt_id: i64,
        at_ms: u64,
        reply: Option<&ReportedUsage>,
    ) -> Option<PromptUsage> {
        let reply_cost = reply
            .and_then(|r| r.cost_amount().zip(r.cost_currency()))
            .and_then(|(a, c)| UsageCost::new(a, c));
        PromptUsage::from_settled(
            prompt_id,
            at_ms,
            [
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
            ],
            (
                reply
                    .and_then(ReportedUsage::context_used)
                    .or(self.context_used),
                reply
                    .and_then(ReportedUsage::context_size)
                    .or(self.context_size),
            ),
            reply_cost.or(self.cost),
        )
    }
}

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
    pub fn accept_before_turn(&mut self) {
        self.accept_early_usage = true;
    }
    pub fn release_before_turn(&mut self, active: bool) {
        if !active {
            self.usage = TurnUsage::new();
            self.accept_early_usage = false;
        }
    }
    pub fn begin_turn(&mut self) {
        self.tool_decisions.clear();
    }
    pub fn abort_dispatch(&mut self) {
        self.usage = TurnUsage::new();
        self.accept_early_usage = false;
    }
    pub fn observe_usage(&mut self, active: bool, reported: &ReportedUsage) {
        if active || self.accept_early_usage {
            self.usage.observe(reported);
        }
    }
    pub fn take_usage(&mut self) -> TurnUsage {
        self.accept_early_usage = false;
        std::mem::take(&mut self.usage)
    }
    pub fn note_decision(
        &mut self,
        tool_id: ToolCallId,
        outcome: ToolOutcomeClass,
        max_tools: usize,
    ) {
        if self.tool_decisions.contains_key(&tool_id) || self.tool_decisions.len() < max_tools {
            self.tool_decisions.insert(tool_id, outcome);
        }
    }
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
                let fallback = if turn_cancel_requested == Some(execution_id) || stopping {
                    ToolOutcomeClass::CancelledByStop
                } else {
                    ToolOutcomeClass::ProviderToolError
                };
                tool.with_outcome_class(fallback)
            }
            Some(ToolStatus::Completed) => {
                self.tool_decisions.remove(tool.id());
                if tool.outcome_class().is_some() {
                    tool
                } else {
                    tool.with_outcome_class(ToolOutcomeClass::Ok)
                }
            }
            _ => tool,
        }
    }
}
