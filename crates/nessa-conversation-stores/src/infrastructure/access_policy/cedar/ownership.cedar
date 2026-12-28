// The owner may be told about it, deleted or not. Only someone this lets
// locate a conversation learns that it was deleted.
@id("owner.locate")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.locate",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// The owner acts on it until it is deleted: every command on it.
@id("owner.act")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.act",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.move")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.move",
    resource is NessaConversation::Conversation
)
when {
    !(principal has app) &&
    !(resource has madeFor) &&
    !(resource has decisionHelper && resource.decisionHelper) &&
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// The owner finishes deleting it after the tombstone is committed. A repeat
// delete returns the same receipt and carries on erasure. A live conversation
// is still `conversation.act`.
@id("owner.erase")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.erase",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    resource.deleted
};

// The owner reads it until it is deleted.
@id("owner.read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.read",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.made_for_locate")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.locate",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization
};

@id("app.made_for_act")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.act",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.made_for_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.read",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.all_chats_locate")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.locate",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("sessions.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.all_chats_act")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.act",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("sessions.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.full_access_needs_all_chats")
forbid (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.act",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    resource has fullAccess &&
    resource.fullAccess &&
    !principal.app.rights.contains("sessions.change.everywhere")
};

@id("app.no_decision_helper_chat")
forbid (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"conversation.locate",
        NessaConversation::Action::"conversation.act",
        NessaConversation::Action::"conversation.read",
        NessaConversation::Action::"changes.read",
        NessaConversation::Action::"changes.guide_write",
        NessaConversation::Action::"artifact.read",
        NessaConversation::Action::"artifact.revise",
        NessaConversation::Action::"artifact.delete",
        NessaConversation::Action::"artifact.comment",
        NessaConversation::Action::"attachment.keep",
        NessaConversation::Action::"share.grant",
        NessaConversation::Action::"share.manage",
        NessaConversation::Action::"share.list",
        NessaConversation::Action::"terminal.use"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    resource has decisionHelper &&
    resource.decisionHelper
};

@id("app.person_chats_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny(["sessions.read.everywhere", "sessions.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.own_artifacts_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "artifacts.read",
        "artifacts.change",
        "artifacts.read.everywhere",
        "artifacts.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.person_artifacts_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "artifacts.read.everywhere",
        "artifacts.change.everywhere"
    ]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.own_artifacts_change")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"artifact.revise",
        NessaConversation::Action::"artifact.delete",
        NessaConversation::Action::"artifact.comment",
        NessaConversation::Action::"attachment.keep"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "artifacts.change",
        "artifacts.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.person_artifacts_change")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"artifact.revise",
        NessaConversation::Action::"artifact.delete",
        NessaConversation::Action::"artifact.comment",
        NessaConversation::Action::"attachment.keep"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("artifacts.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.person_chats_list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.list",
    resource is NessaConversation::Catalogue
)
when {
    principal has app &&
    principal.app.rights.containsAny(["sessions.read.everywhere", "sessions.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// A question an agent asked (`ask_owner`, a turn's questions) is seen and
// answered by the person it is for: the person whose turn asked it. On a
// person's own conversation a question that names no one is its owner's; on
// a group's every question names the member it is for. A question a shared
// turn asked names the person it is shared with, never the owner
@id("owner.decision_settle")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"decision.settle",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted &&
    (if resource has askedOf
     then resource.askedOf == principal.id
     else resource.ownerKind == "person")
};

@id("owner.decision_explain")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"decision.explain",
    resource is NessaConversation::Conversation
)
when {
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    context has explain &&
    context.explain.settled &&
    context.explain has settler &&
    context.explain.settler == principal.id
};

@id("owner.decision_read")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"decision.read",
        NessaConversation::Action::"decision.follow_up"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    (if resource has askedOf
     then resource.askedOf == principal.id
     else resource.ownerKind == "person" && principal in resource.owner)
};

// An unpaired person's own conversations supply their waiting reviews.
@id("review.owner")
permit (
    principal is NessaConversation::ReviewRecipient,
    action == NessaConversation::Action::"review.notice",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// Current admin membership admits an unpaired surface to its organization's
// waiting reviews in the same app namespace. Role interpretation belongs here,
// not in the Rust caller.
@id("review.admin")
permit (
    principal is NessaConversation::ReviewRecipient,
    action == NessaConversation::Action::"review.notice",
    resource is NessaConversation::Conversation
)
when {
    principal.organization == resource.organization &&
    principal.membership == "admin" &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// The owner reads back a file it holds until it is deleted.
@id("owner.artifact_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.read",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.artifact_unlink")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.unlink",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.own_artifact_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.read",
    resource is NessaConversation::Artifact
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("owner.artifact_edit")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"artifact.edit",
        NessaConversation::Action::"artifact.arrange",
        NessaConversation::Action::"artifact.comment",
        NessaConversation::Action::"artifact.delete",
        NessaConversation::Action::"artifact.link",
        NessaConversation::Action::"artifact.unlink"
    ],
    resource is NessaConversation::Artifact
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("owner.library")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"library.read",
        NessaConversation::Action::"library.edit"
    ],
    resource is NessaConversation::Library
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("owner.artifact_revise")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.revise",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.attachment_keep")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"attachment.keep",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.artifact_comment")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"artifact.comment",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// The owner lists their own conversations. Devices ask grant.list for a
// grant-scoped catalogue under their distinct paired subject.
@id("owner.list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"conversation.list",
    resource is NessaConversation::Catalogue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// The source turn can represent its owner only when that owner initiated it.
@id("owner.agent_tools")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.agent_tools",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted
};

// Where the owner's saved turns came from is read by any turn of the owner's
// agents, one another agent started included: reading the chain that reached
// a turn is how its agent tells what the owner asked. It changes nothing.
@id("owner.read_turns")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.read_turns",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("owner.read_project")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.read_project",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    resource has projectLead &&
    resource.projectLead == principal.conversation &&
    resource has decisionHelper &&
    !resource.decisionHelper &&
    !resource.deleted
};

@id("owner.message_project")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.message_project",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    resource has projectLead &&
    resource.projectLead == principal.conversation &&
    resource has decisionHelper &&
    !resource.decisionHelper &&
    !resource.deleted
};

@id("agent.message_project_own_words")
forbid (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.message_project",
    resource is NessaConversation::Conversation
)
when {
    resource has projectLead &&
    resource.projectLead == principal.conversation &&
    context has personWords &&
    context.personWords
};

// Any turn of the owner's agents may ask the owner a question (`ask_owner`),
// one another agent started included: a coordinator woken by a thread's
// report is who most needs to. It only asks; the owner's own next message is
// the answer, and changes nothing else.
@id("owner.ask_owner")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.ask_owner",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("owner.publish_file")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.publish_file",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

// Only a turn the owner started asks the owner to raise the conversation's
// access (`request_access`): the red card is in Nessa's own words, so an
// agent nobody asked to work never puts "Allow full access" in front of the
// owner. Asking changes nothing; the owner's own access command raises it.
@id("owner.request_access")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.request_access",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted
};

@id("owner.start_thread")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.start_thread",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted &&
    context has threadAccess
};

@id("owner.start_thread_above")
forbid (
    principal,
    action == NessaConversation::Action::"conversation.start_thread",
    resource
)
when {
    context has threadAccess &&
    !(context.threadAccess.asked == "ask" ||
      (context.threadAccess.asked == "auto" &&
       (context.threadAccess.current == "auto" || context.threadAccess.current == "full")) ||
      (context.threadAccess.asked == "full" && context.threadAccess.current == "full"))
};

@id("thread.start_elsewhere")
forbid (
    principal,
    action == NessaConversation::Action::"conversation.start_thread",
    resource
)
when {
    context has threadAccess &&
    context.threadAccess.elsewhere &&
    (context.threadAccess.asked == "ask" || resource has madeFor)
};

// A turn the owner started closes a thread its own thread's agent created
// (`close_thread` with a `threadId`). The SDK's record of the spawn names
// that creator; a thread no agent created, or another one created, is not
// this turn's to close.
@id("owner.close_created")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.close_created",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    resource has createdBy &&
    resource.createdBy == principal.conversation &&
    !resource.deleted
};

// The owner's agent reads what the owner's desktop windows show: which
// panes are open, where, and what each holds. An agent tool acts as the
// person whose turn admitted it (`conversation.agent_tools`), so the reader
// here is that person.
@id("owner.workspace_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"workspace.read",
    resource is NessaConversation::Workspace
)
when {
    principal.organization == resource.organization &&
    principal in resource.owner
};

@id("app.workspace_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"workspace.read",
    resource is NessaConversation::Workspace
)
when {
    principal has app &&
    principal.app.rights.containsAny(["window.read.everywhere", "window.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

// The owner's agent, or the owner's own CLI, changes what the owner's
// desktop windows show: opens and closes the side columns and the panel,
// opens, focuses and closes panes. Nobody else's windows, and never a paired
// device's session (refused before this, as a catalogue write). A pane's
// conversation is asked about separately, as `conversation.read`.
@id("owner.workspace_control")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"workspace.control",
    resource is NessaConversation::Workspace
)
when {
    principal.organization == resource.organization &&
    principal in resource.owner
};

@id("app.workspace_control")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"workspace.control",
    resource is NessaConversation::Workspace
)
when {
    principal has app &&
    principal.app.rights.contains("window.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

// The owner makes channels in their own catalogue. Only this action takes a
// folder path; every later request names the channel, never the path.
@id("owner.channel_create")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.create",
    resource is NessaConversation::Catalogue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// The owner lists their own channels.
@id("owner.channel_list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.list",
    resource is NessaConversation::Catalogue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// The owner starts conversations in their own channels, so their agents work
// in that channel's folder.
@id("owner.channel_use")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"channel.use",
        NessaConversation::Action::"channel.read"
    ],
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("app.channel_use")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.use",
    resource is NessaConversation::Channel
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization
};

@id("app.all_chats_channel_use")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.use",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.contains("sessions.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

// The owner manages ordinary runtime settings for this channel.
@id("owner.channel_settings")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.settings",
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization
};

// The owner changes any of their own settings, whatever its level: on their
// own surface the last step is always theirs.
@id("owner.setting_change")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"setting.change",
    resource is NessaConversation::Setting
)
when {
    principal.organization == resource.organization &&
    principal.id == resource.owner
};

// A turn the owner started changes one of their settings only at the level
// an agent may change: a reply style, a model. A setting the agent fills is
// saved by the owner, one only the owner types is never the agent's, and
// one that raises access waits for the owner's Approve on the red card.
@id("agent.setting_change")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"setting.change",
    resource is NessaConversation::Setting
)
when {
    principal.organization == resource.organization &&
    principal.id == resource.owner &&
    principal.ownerInitiated &&
    resource.level == "agent_changes"
};

// Work moves to another owner only by someone in both: in the owner it
// leaves, asked on the conversation or channel, and in the owner it goes to,
// asked on that owner's catalogue. A deleted conversation does not move.
@id("owner.transfer_from")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"owner.transfer",
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("owner.transfer_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"owner.transfer",
    resource is NessaConversation::Channel
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("owner.transfer_to")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"owner.transfer",
    resource is NessaConversation::Catalogue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// The owner opens and types into terminals on their own machine, in their
// own channels' folders (docs/design/terminals.md). A person only: an agent
// turn never opens, reads or types into a terminal. A terminal, like the
// disk its changes are read from, is the person's machine: work a group owns
// never reaches it, so these permits need an owner that is a person.
@id("owner.terminal_use")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"terminal.use",
    resource is NessaConversation::Catalogue
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

// Run opens a terminal where one of the owner's conversations works, until
// that conversation is deleted. A person only, as above.
@id("owner.terminal_run")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"terminal.use",
    resource is NessaConversation::Conversation
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.terminal_use")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"terminal.use",
    resource is NessaConversation::Catalogue
)
when {
    principal has app &&
    principal.app.rights.contains("terminals.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.terminal_run")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"terminal.use",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("terminals.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.terminal_use_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"terminal.use",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.contains("terminals.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

// The owner reads what changed in the repository that holds one of their
// conversations' folders, and the guide kept for it (docs/design/change-review.md).
// It reads their disk, untracked files included, so no grant reaches it.
@id("owner.changes_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.read",
    resource is NessaConversation::Conversation
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// The owner writes the guide for that change.
@id("owner.changes_guide_write")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.guide_write",
    resource is NessaConversation::Conversation
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

// Any turn of the owner's agent reads its own conversation's change
// (`read_changes`), as it could read the files itself.
@id("agent.changes_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"changes.read",
    resource is NessaConversation::Conversation
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

// Any turn of the owner's agent writes the guide for its own conversation's
// change (`set_change_guide`): it explains work, and changes no file.
@id("agent.changes_guide_write")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"changes.guide_write",
    resource is NessaConversation::Conversation
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

// Any turn of the owner's agent records the plan it keeps for its own
// conversation (`update_plan`): it shows the person the work, and changes
// nothing else.
@id("agent.plan_and_post")
permit (
    principal is NessaConversation::AgentTurn,
    action in [
        NessaConversation::Action::"plan.write",
        NessaConversation::Action::"conversation.post"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.agent_tools")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.agent_tools",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted &&
    context has appHolds &&
    context has appNeedsOneOf &&
    context.appHolds.containsAny(context.appNeedsOneOf)
};

@id("app.start_thread")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.start_thread",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted &&
    context has threadAccess
};

@id("app.close_created")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.close_created",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    resource has createdBy &&
    resource.createdBy == principal.conversation &&
    !resource.deleted
};

@id("app.agent_reads_and_plans")
permit (
    principal is NessaConversation::AgentTurn,
    action in [
        NessaConversation::Action::"conversation.read_turns",
        NessaConversation::Action::"plan.write",
        NessaConversation::Action::"conversation.post"
    ],
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.agent_publishes")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"conversation.publish_file",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    context has appHolds &&
    context has appNeedsOneOf &&
    context.appHolds.containsAny(context.appNeedsOneOf)
};

@id("agent.app_records_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"app.records.read",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.containsAny(["records.read", "records.change"])
};

@id("agent.app_records_change")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"app.records.change",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.contains("records.change")
};

@id("agent.app_machines_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"app.machines.read",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.containsAny(["compute.read.everywhere", "compute.change.everywhere"])
};

@id("agent.app_machines_use")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"app.machines.use",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.contains("compute.change.everywhere")
};

@id("agent.workflows")
permit (
    principal is NessaConversation::AgentTurn,
    action in
        [NessaConversation::Action::"workflows.read",
         NessaConversation::Action::"workflows.change"],
    resource is NessaConversation::Conversation
)
when {
    !(resource has madeFor) &&
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted
};

@id("agent.app_workflows_read")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"workflows.read",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.ownerKind == "person" &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.containsAny(["workflows.read.everywhere", "workflows.change.everywhere"])
};

@id("agent.app_workflows_change")
permit (
    principal is NessaConversation::AgentTurn,
    action == NessaConversation::Action::"workflows.change",
    resource is NessaConversation::Conversation
)
when {
    resource has madeFor &&
    resource.ownerKind == "person" &&
    (principal in resource.owner || resource.madeFor == principal.id) &&
    principal.organization == resource.organization &&
    principal.ownerInitiated &&
    !resource.deleted &&
    context has appHolds &&
    context.appHolds.contains("workflows.change.everywhere")
};

@id("owner.workflows_start_due")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"workflows.start_due",
    resource is NessaConversation::Catalogue
)
when {
    resource.ownerKind == "person" &&
    principal in resource.owner &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    context has memberNow &&
    context.memberNow &&
    (if context has appHolds then context.appHolds.contains("workflows.change.everywhere") else true)
};

@id("app.companion_show")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"companion.show",
    resource is NessaConversation::Conversation
)
when {
    context has appHolds &&
    ((context.appHolds.contains("sessions.change.everywhere") && context has appActsFor &&
      resource.owner == context.appActsFor) ||
     (context.appHolds.contains("sessions.change") &&
      resource has madeFor &&
      resource.madeFor == principal.id &&
      !(resource has fullAccess && resource.fullAccess))) &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.companion_own")
permit (
    principal is NessaConversation::Person,
    action in [
        NessaConversation::Action::"companion.set",
        NessaConversation::Action::"companion.remove"
    ],
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    context has companion &&
    context.companion has app &&
    context.companion.app == principal.app.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("person.companion_set")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"companion.set",
    resource is NessaConversation::Conversation
)
when {
    context has companion &&
    !context.companion.askedByApp &&
    !(context.companion has app) &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("person.companion_remove")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"companion.remove",
    resource is NessaConversation::Conversation
)
when {
    context has companion &&
    !context.companion.askedByApp &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.projects_create")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.create",
    resource is NessaConversation::Catalogue
)
when {
    principal has app &&
    principal.app.rights.contains("projects.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.no_projects_of_its_own")
forbid (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.create",
    resource is NessaConversation::Catalogue
)
when {
    principal has app &&
    resource.owner != principal.app.actsFor
};

@id("app.projects_list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.list",
    resource is NessaConversation::Catalogue
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.read.everywhere", "projects.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.all_projects_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.read",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.read.everywhere", "projects.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.project_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.read",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.read", "projects.change", "projects.read.everywhere", "projects.change.everywhere"]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.project_settings")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.settings",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.change", "projects.change.everywhere"]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.all_projects_settings")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"channel.settings",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.contains("projects.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.project_changes_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.read", "projects.change", "projects.read.everywhere", "projects.change.everywhere"]) &&
    resource.ownerKind == "person" &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.project_guide_write")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.guide_write",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.change", "projects.change.everywhere"]) &&
    resource.ownerKind == "person" &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.all_projects_changes_read")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny(["projects.read.everywhere", "projects.change.everywhere"]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.all_projects_guide_write")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.guide_write",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("projects.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.changes_read_by_right")
forbid (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.read",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    !principal.app.rights.containsAny(["projects.read.everywhere", "projects.change.everywhere"]) &&
    !(resource has madeFor && resource.madeFor == principal.id &&
        principal.app.rights.containsAny(["projects.read", "projects.change"]))
};

@id("app.guide_written_by_right")
forbid (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"changes.guide_write",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    !principal.app.rights.contains("projects.change.everywhere") &&
    !(resource has madeFor && resource.madeFor == principal.id &&
        principal.app.rights.contains("projects.change"))
};

@id("app.own_share_grant")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.change",
        "sharing.change.everywhere"
    ]) &&
    context.request has grantee &&
    context.request.grantee.owner != resource.owner &&
    !context.request.grantee.outside &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    !resource.deleted
};

@id("app.own_share_manage")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.manage",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.change",
        "sharing.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.own_share_list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.list",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.read",
        "sharing.change",
        "sharing.read.everywhere",
        "sharing.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.person_share_grant")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("sharing.change.everywhere") &&
    context.request has grantee &&
    context.request.grantee.owner != resource.owner &&
    !context.request.grantee.outside &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace &&
    !resource.deleted
};

@id("app.person_share_manage")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.manage",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.contains("sharing.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.person_share_list")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.list",
    resource is NessaConversation::Conversation
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.read.everywhere",
        "sharing.change.everywhere"
    ]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization &&
    principal.appNamespace == resource.appNamespace
};

@id("app.own_share_grant_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.change",
        "sharing.change.everywhere"
    ]) &&
    context.request has grantee &&
    context.request.grantee.owner != resource.owner &&
    !context.request.grantee.outside &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.own_share_manage_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.manage",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.change",
        "sharing.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.own_share_list_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.list",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.read",
        "sharing.change",
        "sharing.read.everywhere",
        "sharing.change.everywhere"
    ]) &&
    resource has madeFor &&
    resource.madeFor == principal.id &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.person_share_grant_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.grant",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.contains("sharing.change.everywhere") &&
    context.request has grantee &&
    context.request.grantee.owner != resource.owner &&
    !context.request.grantee.outside &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.person_share_manage_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.manage",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.contains("sharing.change.everywhere") &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};

@id("app.person_share_list_channel")
permit (
    principal is NessaConversation::Person,
    action == NessaConversation::Action::"share.list",
    resource is NessaConversation::Channel
)
when {
    principal has app &&
    principal.app.rights.containsAny([
        "sharing.read.everywhere",
        "sharing.change.everywhere"
    ]) &&
    resource.owner == principal.app.actsFor &&
    principal.organization == resource.organization
};
