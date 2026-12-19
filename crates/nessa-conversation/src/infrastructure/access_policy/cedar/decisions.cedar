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

@id("decision.known_writers_only")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when { context has settle }
unless { ["chat", "pill", "voice", "auto_pick"].contains(context.settle.actor) };
