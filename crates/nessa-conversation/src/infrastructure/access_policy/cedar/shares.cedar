// Who may share a conversation, and with whom. Sharing is the owner's: a
// paired reader is never permitted it, whoever it signs in as.
// `context.target` is the party a share grants to, as the receiver
// authority and the credential registry answer for it: the organization
// and owner its receiver binding names, the grants its credential holds,
// and this gateway, the resource those grants must be on.

// The owner shares a conversation that is not deleted with a party paired
// by them, in their organization, that holds `conversation.read` on this
// gateway: an environment's credential serves and never reads, so a share
// to it would record a reader that is not one.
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
        action: "conversation.read",
        organization: context.target.gateway.organization,
        resource: context.target.gateway.resource
    })
};

// Taking a share away needs no more than ownership: a deleted
// conversation's shares can still be revoked.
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

// The owner lists a conversation's shares, deleted or not.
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

// A share that includes use drives the chat it reaches: it starts, steers
// and stops turns, answers their reviews, and lets each tool call of a turn
// it started run. Only while the chat's agent runs on an API key, so a
// share never spends its owner's personal subscription.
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

// A question a turn asked is for the person who started it. A person who
// started it through a share answers it while a share still lets them use
// the chat.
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

// A share reaches only an active member of the organization: someone whose
// membership ended, or who is denied, holds no share, not even one naming
// them. The registry's answer is read when the request is asked.
@id("share.member_only")
forbid (principal, action, resource)
when { context has share && !(context has memberNow && context.memberNow) };

// A turn a share started calls Nessa's own tools that a turn of the owner's
// agent may (read its turns, ask, publish a file, read or explain its change,
// keep its plan) while the share still lets the person who started it use
// the chat, on an API key: the share, not the name the chat was opened in,
// decides them.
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
