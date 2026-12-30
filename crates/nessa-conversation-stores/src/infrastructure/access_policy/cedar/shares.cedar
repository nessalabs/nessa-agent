
@id("owner.share")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.share",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    context has target &&
    context.target.organization == principal.organization &&
    context.target.bindingOwner == principal.id &&
    context.target.grants.contains({
        action: "sessions.history",
        organization: context.target.gateway.organization,
        resource: context.target.gateway.resource
    })
};

@id("owner.unshare")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.unshare",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("owner.shares")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.shares",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("share.read")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"conversation.read",
        NessaConversation::Action::"artifact.read"
    ],
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    principal in context.share.subject &&
    context.share.capabilities.contains("read") &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("owner.share_grant")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Conversation
)
when {
    context.request has grantee &&
    !(context.request.grantee.kind == "person" &&
      context.request.grantee.id == principal.id) &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.share_grant_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Channel
)
when {
    context.request has grantee &&
    !(context.request.grantee.kind == "person" &&
      context.request.grantee.id == principal.id) &&
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("owner.share_manage")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"share.manage",
        NessaConversation::Action::"share.list"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("owner.share_manage_channel")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"share.manage",
        NessaConversation::Action::"share.list"
    ],
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("share.comment")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"conversation.comment",
        NessaConversation::Action::"artifact.comment"
    ],
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    principal in context.share.subject &&
    context.share.capabilities.contains("comment") &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.drive")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.drive",
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    context has agentCredential &&
    context.agentCredential == "api_key" &&
    principal in context.share.subject &&
    context.share.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.has_drive")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.share_drive",
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    principal in context.share.subject &&
    context.share.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.decision_settle")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"decision.settle",
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    context has agentCredential &&
    context.agentCredential == "api_key" &&
    principal in context.share.subject &&
    context.share.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    resource has askedOf &&
    resource.askedOf == principal.id &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.helper_decision_screen")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"decision.screen",
    resource is NessaConversation::Conversation
)
when {
    principal.isHelper &&
    context has share &&
    context has nowMs &&
    context has agentCredential &&
    context.agentCredential == "api_key" &&
    principal in context.share.subject &&
    context.share.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    resource has askedOf &&
    resource.askedOf == principal.id &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.helper_context_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"helper.context_read",
    resource is NessaConversation::Conversation
)
when {
    principal.isHelper &&
    context has share &&
    context has nowMs &&
    principal in context.share.subject &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("share.member_only")
forbid (principal, action, resource)
when { context has share && !(context has memberNow && context.memberNow) };

@id("share.turn_tools")
permit (
    principal is NessaConversation::AgentTurn,
    action in [
        NessaConversation::Action::"conversation.read_turns",
        NessaConversation::Action::"conversation.ask_owner",
        NessaConversation::Action::"conversation.publish_file",
        NessaConversation::Action::"changes.read",
        NessaConversation::Action::"changes.guide_write",
        NessaConversation::Action::"plan.write",
        NessaConversation::Action::"view.show",
        NessaConversation::Action::"conversation.post",
        NessaConversation::Action::"project.rules"
    ],
    resource is NessaConversation::Conversation
)
when {
    context has share &&
    context has nowMs &&
    context has agentCredential &&
    context.agentCredential == "api_key" &&
    !principal.ownerInitiated &&
    principal in context.share.subject &&
    context.share.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};
