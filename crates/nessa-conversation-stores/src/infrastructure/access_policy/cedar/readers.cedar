
@id("grant.list")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"conversation.list",
    resource is NessaConversation::Catalogue
)
when {
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner &&
    principal.signedInAs == principal.bindingOwner
};

@id("webhook.read")
permit (
    principal is NessaConversation::WebhookReader,
    action == NessaConversation::Action::"conversation.read",
    resource is NessaConversation::Conversation
)
when {
    principal.organization == resource.organization &&
    principal.registrationOwner == resource.owner &&
    !resource.deleted &&
    context has capabilities && context.capabilities.contains("read") &&
    context has target &&
    context.target.grants.contains({
        action: "sessions.history",
        organization: context.target.gateway.organization,
        resource: context.target.gateway.resource
    })
};

@id("grant.read")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"conversation.read",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("read") &&
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner &&
    !resource.deleted
};

@id("grant.artifact_read")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"artifact.read",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("read") &&
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner &&
    !resource.deleted
};

@id("grant.catalogue_entry")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"catalogue.entry",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("read") &&
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner
};

@id("grant.comment")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"conversation.comment",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("comment") &&
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner &&
    !resource.deleted
};

@id("grant.drive")
permit (
    principal is NessaConversation::Reader,
    action == NessaConversation::Action::"conversation.drive",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("drive") &&
    principal.organization == resource.organization &&
    principal.bindingOwner == resource.owner &&
    !resource.deleted
};

@id("drive.text_only")
forbid (
    principal,
    action == NessaConversation::Action::"conversation.drive",
    resource
)
when {
    context.request.attachments ||
    context.request.files ||
    (context.request has receiptOperation &&
     context.request.receiptOperation == "create")
};

@id("grant.note_deliver")
permit (
    principal is NessaConversation::GrantHolder,
    action == NessaConversation::Action::"note.deliver",
    resource is NessaConversation::Conversation
)
when {
    context has capabilities &&
    context.capabilities.contains("comment") &&
    !resource.deleted
};

