//! A finished span and the attribute values a view reads back.
#![deny(missing_docs)]

use std::collections::BTreeMap;
use std::time::Duration;

/// One attribute value. Strings stay owned text; token counts are integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttributeValue {
    /// UTF-8 text.
    String(String),
    /// A signed integer. Token counts fit; a count that does not is not recorded.
    Int(i64),
    /// A flag, such as whether native hooks were allowed.
    Bool(bool),
    /// An ordered list of strings, such as finish reasons.
    Strings(Vec<String>),
}

/// Whether the span ended in error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanStatus {
    /// The operation completed.
    Ok,
    /// The operation failed. `error_type` is a stable label, not display text.
    Error {
        /// Stable failure label, also stored as `error.type`.
        error_type: String,
    },
}

/// One finished span. Fields are fixed once the recorder closes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenAiSpan {
    trace_id: String,
    span_id: String,
    parent_span_id: Option<String>,
    name: String,
    operation: String,
    start: Duration,
    end: Duration,
    status: SpanStatus,
    attributes: BTreeMap<String, AttributeValue>,
}

impl GenAiSpan {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        trace_id: String,
        span_id: String,
        parent_span_id: Option<String>,
        name: String,
        operation: String,
        start: Duration,
        end: Duration,
        status: SpanStatus,
        attributes: BTreeMap<String, AttributeValue>,
    ) -> Self {
        Self {
            trace_id,
            span_id,
            parent_span_id,
            name,
            operation,
            start,
            end,
            status,
            attributes,
        }
    }

    /// Trace shared by every span of one turn.
    pub fn trace_id(&self) -> &str {
        &self.trace_id
    }

    /// This span's own identity.
    pub fn span_id(&self) -> &str {
        &self.span_id
    }

    /// Parent span, when this span is not the turn root.
    pub fn parent_span_id(&self) -> Option<&str> {
        self.parent_span_id.as_deref()
    }

    /// Span name, `invoke_agent {agent}`, `chat {model}`, or `execute_tool {tool}`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `gen_ai.operation.name`: `invoke_agent`, `chat`, or `execute_tool`.
    pub fn operation(&self) -> &str {
        &self.operation
    }

    /// Start, as a duration after the clock origin the caller supplied.
    pub fn start(&self) -> Duration {
        self.start
    }

    /// End, on the same clock as [`Self::start`].
    pub fn end(&self) -> Duration {
        self.end
    }

    /// Outcome of this span.
    pub fn status(&self) -> &SpanStatus {
        &self.status
    }

    /// Attributes in key order. `gen_ai.*` follows the GenAI semantic
    /// conventions. `nessa.*` is documented in `docs/design/agent_execution/gen-ai-traces.md`.
    pub fn attributes(&self) -> &BTreeMap<String, AttributeValue> {
        &self.attributes
    }

    /// The string stored at `key`, when that attribute is a string.
    pub fn string(&self, key: &str) -> Option<&str> {
        match self.attributes.get(key) {
            Some(AttributeValue::String(value)) => Some(value),
            _ => None,
        }
    }

    /// The integer stored at `key`, when that attribute is an integer.
    pub fn int(&self, key: &str) -> Option<i64> {
        match self.attributes.get(key) {
            Some(AttributeValue::Int(value)) => Some(*value),
            _ => None,
        }
    }

    /// The flag stored at `key`, when that attribute is a boolean.
    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.attributes.get(key) {
            Some(AttributeValue::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    /// The string list stored at `key`, when that attribute is a list.
    pub fn strings(&self, key: &str) -> Option<&[String]> {
        match self.attributes.get(key) {
            Some(AttributeValue::Strings(value)) => Some(value),
            _ => None,
        }
    }

    /// This span plus `value` at `key`. A key already present is replaced.
    pub(super) fn with_attribute(mut self, key: &str, value: AttributeValue) -> Self {
        self.attributes.insert(key.to_owned(), value);
        self
    }

    /// This span without `key`. A missing key leaves the attributes unchanged.
    pub(super) fn without_attribute(mut self, key: &str) -> Self {
        self.attributes.remove(key);
        self
    }

    /// This span with a different name. The name is retained text, so the store
    /// shortens an oversized tool title here.
    pub(super) fn with_name(mut self, name: String) -> Self {
        self.name = name;
        self
    }
}

pub use nessa_agent_domain::agent_execution::executions::ReportedUsage;
