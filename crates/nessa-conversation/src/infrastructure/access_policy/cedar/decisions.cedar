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

@id("decision.explain_only_settler_in_window")
forbid (
    principal,
    action == NessaConversation::Action::"decision.explain",
    resource
)
unless {
    context has explain &&
    context.explain.settled &&
    context.explain has settler &&
    context.explain.settler == principal.id &&
    context.explain has settledAtMs &&
    context.explain.nowMs >= context.explain.settledAtMs &&
    context.explain.nowMs - context.explain.settledAtMs <= context.explain.windowMs
};

@id("decision.rule_question_person_only")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when {
    context has settle &&
    context.settle.askKind == "rule"
}
unless {
    ["chat", "pill", "voice"].contains(context.settle.actor)
};

@id("decision.no_auto_on_stale_rule")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when {
    context has settle &&
    context.settle.staleRuleBasis &&
    ["auto_pick", "helper"].contains(context.settle.actor)
};

@id("project.rules_agent_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"project.rules",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("rule.person_change")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"rule.change",
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    context has ruleChange &&
    context.ruleChange.actor == "person" &&
    [
        "propose",
        "confirm",
        "reject",
        "edit",
        "retire",
        "decline",
        "ask_question"
    ].contains(context.ruleChange.operation)
};

@id("rule.helper_propose_or_question")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"rule.change",
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    context has ruleChange &&
    context.ruleChange.actor == "helper" &&
    ["propose", "ask_question"].contains(context.ruleChange.operation)
};

@id("rule.only_person_commits")
forbid (
    principal,
    action == NessaConversation::Action::"rule.change",
    resource
)
unless {
    context has ruleChange &&
    (context.ruleChange.actor == "person" ||
     !["confirm", "reject", "edit", "retire", "decline"].contains(context.ruleChange.operation))
};
