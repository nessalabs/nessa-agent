//! `follow` lines on stdout, one JSON object per line in arrival order:
//! `following`, `pass` (its `report` is the `sync-records` object), `view`
//! for each view whose cursor moved, and a final `ended`. Refusals before
//! following are not follow lines.
use super::online::{gateway_failure, write};
use super::CommandError;
use crate::read_only_sync::application::follow::{
    End, EndReason, FollowEvents, Following, OutputLost, Trigger, ViewCursor,
};
use serde_json::{json, Value};
use std::io::Write;

/// The follow loop's lines, written to the supplied output. `enrollment` is
/// the pinned status the run was admitted under.
pub(crate) struct FollowLines<'a> {
    output: &'a mut dyn Write,
    enrollment: Value,
}
impl<'a> FollowLines<'a> {
    pub(crate) fn new(output: &'a mut dyn Write, enrollment: Value) -> Self {
        Self { output, enrollment }
    }
    fn line(&mut self, value: Value) -> Result<(), OutputLost> {
        write(value, self.output).map_err(|_| OutputLost)
    }
    /// The final line. `recheck` is the pinned status asked after an
    /// authority refusal, or `null`. Only a clean end succeeds.
    pub(crate) fn end(&mut self, end: End, recheck: Value) -> Result<(), CommandError> {
        let reason = match end.reason {
            EndReason::PassesExhausted => "passesExhausted",
            EndReason::Idle => "idle",
            EndReason::FollowRefused => "followRefused",
            EndReason::Unauthorized => "not_signed_in",
            EndReason::Unavailable => "unavailable",
            EndReason::PassFailed => "passFailed",
            EndReason::FollowEnded => "followEnded",
            EndReason::ConnectionClosed => "connectionClosed",
        };
        let cause = end.cause.map(gateway_failure);
        let line = json!({"kind":"ended","reason":reason,"cause":cause,"recheck":recheck});
        write(line, self.output)?;
        if end.clean() {
            Ok(())
        } else {
            Err(CommandError::OnlineRefused)
        }
    }
}
impl FollowEvents<Value> for FollowLines<'_> {
    fn following(&mut self, following: &Following) -> Result<(), OutputLost> {
        let line = json!({"kind":"following",
            "connectionOperation":following.operation.to_string(),"enrollment":self.enrollment});
        self.line(line)
    }
    fn pass(&mut self, trigger: Trigger, report: &Value) -> Result<(), OutputLost> {
        let trigger = match trigger {
            Trigger::Recheck => "recheck",
            Trigger::View => "view",
            Trigger::Incomplete => "incomplete",
            Trigger::Preparing => "preparing",
        };
        self.line(json!({"kind":"pass","trigger":trigger,"report":report}))
    }
    fn view(&mut self, cursor: &ViewCursor, during_pass: bool) -> Result<(), OutputLost> {
        let line = json!({"kind":"view",
            "cursor":{"incarnation":cursor.incarnation,"position":cursor.position},
            "duringPass":during_pass});
        self.line(line)
    }
}
