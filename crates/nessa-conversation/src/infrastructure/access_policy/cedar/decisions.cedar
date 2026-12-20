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

@id("decision.return_only_from_pill")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when { context has settle && context.settle.kind == "returned" }
unless { context.settle.actor == "pill" };

@id("decision.voice_only_easy")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when { context has settle && context.settle.actor == "voice" }
unless {
    context.settle.kind == "decided" &&
    context.settle has voice &&
    context.settle.voice.grantLive &&
    context.settle.voice.choiceEasy &&
    !context.settle.voice.ownWords &&
    !context.settle.voice.access
};
