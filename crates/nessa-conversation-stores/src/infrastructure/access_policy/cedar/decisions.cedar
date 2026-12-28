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
unless { ["pill", "helper"].contains(context.settle.actor) };

@id("decision.no_ui_on_unshown_ask")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when {
    context has settle &&
    context.settle.stillScreening &&
    ["pill", "voice", "auto_pick"].contains(context.settle.actor)
};

@id("decision.helper_return_only_when_allowed")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when {
    context has settle &&
    context.settle.actor == "helper" &&
    context.settle.kind != "decided"
}
unless {
    context.settle.kind == "returned" &&
    context.settle.stillScreening &&
    context.settle.askKind != "rule" &&
    context.settle has helper &&
    context.settle.helper.sendBackOn &&
    !context.settle.helper.access
};

@id("decision.helper_answer_only_easy")
forbid (
    principal,
    action == NessaConversation::Action::"decision.settle",
    resource
)
when {
    context has settle &&
    context.settle.actor == "helper" &&
    context.settle.kind == "decided"
}
unless {
    context.settle.stillScreening &&
    context.settle.askKind != "rule" &&
    context.settle has helper &&
    context.settle.helper.answerOn &&
    context.settle.helper.choiceEasy &&
    !context.settle.helper.access
};

@id("decision.follow_up_person_only")
forbid (
    principal,
    action == NessaConversation::Action::"decision.follow_up",
    resource
)
unless {
    context has followUp &&
    ["owner", "shared"].contains(context.followUp.initiator)
};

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
    principal.isHelper &&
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

@id("helper.only_allowed_actions")
forbid (
    principal is NessaConversation::AgentTurn,
    action,
    resource
)
when { principal.isHelper }
unless {
    action in [
        NessaConversation::Action::"decision.screen",
        NessaConversation::Action::"helper.context_read",
        NessaConversation::Action::"helper.notes_write",
        NessaConversation::Action::"conversation.read_turns",
        NessaConversation::Action::"changes.read",
        NessaConversation::Action::"project.rules",
        NessaConversation::Action::"rule.change"
    ]
};

@id("helper.decision_screen")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"decision.screen",
    resource is NessaConversation::Conversation
)
when {
    principal.isHelper &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    (if resource has askedOf then resource.askedOf == principal.id else resource.ownerKind == "person")
};

@id("helper.context_read_conversation")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"helper.context_read",
    resource is NessaConversation::Conversation
)
when {
    principal.isHelper &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("helper.context_read_channel")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"helper.context_read",
    resource is NessaConversation::Channel
)
when {
    principal.isHelper &&
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("helper.notes_write")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"helper.notes_write",
    resource is NessaConversation::Channel
)
when {
    principal.isHelper &&
    principal in resource.owner &&
    principal.organization == resource.organization
};
