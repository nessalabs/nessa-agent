// How an agent's ask may end (`decision.settle`). Who an ask is for is
// `owner.decision_settle` and `share.decision_settle`; this file holds what
// a writer that is not the person needs on top of that.
//
// Auto-pick sends the recommended choice for the person it was asked of,
// and only when every fact below holds now: the agent allowed it, the
// choice is easy to undo, it is not an access request, the person's
// auto-pick setting is on and not paused for this ask, and the wait,
// counted from when the ask was shown, is over.
@id("decision.auto_pick_only_when_due")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when { context has settle && context.settle.actor == "auto_pick" }
unless {
    context.settle has autoPick &&
    context.settle.autoPick.agentAllowed &&
    context.settle.autoPick.recommendedEasy &&
    !context.settle.autoPick.access &&
    context.settle.autoPick.settingOn &&
    !context.settle.autoPick.paused &&
    context.settle.autoPick has dueMs &&
    context.settle.autoPick.nowMs >= context.settle.autoPick.dueMs
};
