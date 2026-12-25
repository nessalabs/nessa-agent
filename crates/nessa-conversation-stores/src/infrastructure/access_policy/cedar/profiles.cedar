@id("profile.read")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"profile.read",
  resource is NessaConversation::Profile
)
when
{
  principal.organization == resource.organization &&
  (principal in resource.owner ||
   resource.ownerIsRoot ||
   (context has actorRole && context.actorRole == "admin"))
};

@id("profile.manage")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"profile.manage",
  resource is NessaConversation::Profile
)
when
{
  principal.organization == resource.organization &&
  ((principal in resource.owner && !resource.ownerIsRoot) ||
   (context has actorRole && context.actorRole == "admin"))
};

@id("connector.attach")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"connector.attach",
  resource is NessaConversation::Profile
)
when
{
  principal.organization == resource.organization &&
  ((principal in resource.owner && !resource.ownerIsRoot) ||
   (context has actorRole && context.actorRole == "admin")) &&
  context has connector &&
  context.connector.ownerKind == "group" &&
  (context.connector.owner == resource.owner || context.connector.ownerIsRoot)
};

@id("profile.no_person_connector")
forbid (
  principal,
  action == NessaConversation::Action::"connector.attach",
  resource
)
when { context has connector && context.connector.ownerKind == "person" };

@id("connector.read")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"connector.read",
  resource is NessaConversation::Connector
)
when
{
  principal.organization == resource.organization &&
  (principal in resource.owner ||
   resource.ownerIsRoot ||
   (context has actorRole && context.actorRole == "admin"))
};

@id("connector.manage")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"connector.manage",
  resource is NessaConversation::Connector
)
when
{
  principal.organization == resource.organization &&
  ((principal in resource.owner && !resource.ownerIsRoot) ||
   (context has actorRole && context.actorRole == "admin"))
};

@id("conversation.set_profile")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"conversation.set_profile",
  resource is NessaConversation::Conversation
)
when
{
  principal.organization == resource.organization &&
  principal in resource.owner &&
  resource.ownerKind == "group" &&
  !resource.deleted &&
  context has profile &&
  (context.profile.ownerIsRoot || context.profile.owner == resource.owner)
};

@id("connector.use")
permit (
  principal is NessaConversation::AgentTurn,
  action == NessaConversation::Action::"connector.use",
  resource is NessaConversation::Connector
)
when
{
  principal.organization == resource.organization &&
  context has profile &&
  context.profile.connectors.contains(resource.connectorId) &&
  (principal in resource.owner || resource.ownerIsRoot) &&
  context has chat &&
  context.chat.ownerKind == "group" &&
  (resource.owner == context.chat.owner || resource.ownerIsRoot)
};

@id("team_chat.no_person_connector")
forbid (
  principal,
  action == NessaConversation::Action::"connector.use",
  resource is NessaConversation::Connector
)
when { resource.ownerKind == "person" };

@id("conversation.steer")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"conversation.steer",
  resource is NessaConversation::Conversation
)
when
{
  principal.organization == resource.organization &&
  principal in resource.owner &&
  resource.ownerKind == "group" &&
  !resource.deleted
};

@id("conversation.choose_runtime")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"conversation.choose_runtime",
  resource is NessaConversation::Conversation
)
when
{
  principal in resource.owner &&
  principal.organization == resource.organization &&
  !resource.deleted
};

@id("app.made_for_choose_runtime")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"conversation.choose_runtime",
  resource is NessaConversation::Conversation
)
when
{
  resource has madeFor &&
  resource.madeFor == principal.id &&
  principal.organization == resource.organization &&
  !resource.deleted
};

@id("app.all_chats_choose_runtime")
permit (
  principal is NessaConversation::Person,
  action == NessaConversation::Action::"conversation.choose_runtime",
  resource is NessaConversation::Conversation
)
when
{
  principal has app &&
  principal.app.rights.contains("sessions.change.everywhere") &&
  resource.owner == principal.app.actsFor &&
  principal.organization == resource.organization &&
  principal.appNamespace == resource.appNamespace &&
  !resource.deleted
};

@id("team_chat.runtime_from_profile")
forbid (
  principal,
  action == NessaConversation::Action::"conversation.choose_runtime",
  resource is NessaConversation::Conversation
)
when
{
  resource.ownerKind == "group" &&
  context has teamProfiles &&
  context.teamProfiles
};

@id("hosted.no_person_owner")
forbid (
  principal,
  action in
    [NessaConversation::Action::"channel.create",
     NessaConversation::Action::"owner.transfer"],
  resource is NessaConversation::Catalogue
)
when { context has hosted && context.hosted && resource.ownerKind == "person" };

@id("hosted.no_person_conversation")
forbid (
  principal,
  action in
    [NessaConversation::Action::"conversation.act",
     NessaConversation::Action::"attachment.keep"],
  resource is NessaConversation::Conversation
)
when { context has hosted && context.hosted && resource.ownerKind == "person" };
