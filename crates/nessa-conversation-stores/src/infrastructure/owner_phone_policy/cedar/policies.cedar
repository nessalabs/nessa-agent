// Raw identity and receiver facts; no computed access verdict enters this bundle.
@id("owner-phone.invalid-linkage")
forbid (principal is NessaPhone::Phone, action, resource is NessaPhone::Scope)
when {
    principal.owner != principal.purposeOwner ||
    principal.organization != principal.purposeOrganization ||
    principal.membership != principal.purposeMembership ||
    principal.audience != principal.purposeAudience ||
    principal.credential != principal.purposeCredential ||
    principal.purposeAudience != resource.gatewayId ||
    principal.receiverId != principal.purposeReceiver ||
    principal.receiverOwner != principal.purposeOwner ||
    principal.receiverOrganization != principal.purposeOrganization ||
    principal.receiverCredential != principal.purposeCredential ||
    !principal.receiverActive
};

@id("owner-phone.foreign-organization")
forbid (principal is NessaPhone::Phone, action, resource is NessaPhone::Scope)
when { principal.purposeOrganization != resource.organization };

@id("owner-phone.current-linkage")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"phone.context", resource is NessaPhone::Scope);

@id("owner-phone.chat-reads")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "sessions.read" &&
    ["sessions.get", "sessions.list", "sessions.listAll",
     "sessions.getReceipt", "sessions.getNote", "reviews.read",
     "questions.read", "sessions.followView", "sessions.followList",
     "sessions.follow", "sessions.getActiveTurn", "sessions.getEarlier"].contains(context.method)
};

@id("owner-phone.chat-changes")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "sessions.change" &&
    ["sessions.create", "sessions.send", "sessions.steer",
     "turns.remove", "turns.stop", "sessions.addNote",
     "reviews.answer", "questions.answer", "reviews.cancel",
     "sessions.close", "sessions.archive", "sessions.unarchive",
     "sessions.delete", "sessions.rename", "sessions.reorderTurns"].contains(context.method)
};

@id("owner-phone.uploads")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "artifacts.change" &&
    ["attachments.beginUpload", "attachments.writeUpload"].contains(context.method)
};

// The phone's sidebar lists the owner's channels. Listing reads only the
// catalogue; making a channel names a folder on the owner's machine, which
// stays the desktop's to do, so projects.create is not this purpose.
@id("owner-phone.channel-list")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "projects.read" && context.method == "projects.list"
};

@id("owner-phone.task-reads")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "issues.read" &&
    ["issues.follow", "issues.listChildren", "issues.get"].contains(context.method)
};

@id("owner-phone.task-changes")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    context.publishedAction == "issues.change" &&
    ["issues.create", "issues.setStatus", "issues.setLead",
     "issues.update", "issues.addComment"].contains(context.method)
};

@id("owner-phone.native-read-methods")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    ((context.publishedAction == "sessions.history" &&
      ["sessions.getRecordsHead", "sessions.listRecords", "sessions.getCatalogHead",
       "sessions.listCatalog", "sessions.getCatalogEntry"].contains(context.method)) ||
     (context.publishedAction == "artifacts.read" && context.method == "artifacts.read"))
};

@id("owner-phone.current-session")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when { context has method && context.method == "connection.get" && !(context has publishedAction) };

@id("owner-phone.configured-runtimes")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"product.request", resource is NessaPhone::Scope)
when {
    context has method && context has publishedAction &&
    ((context.publishedAction == "machines.read" &&
      ["gateway.getHealth", "gateway.getReach"].contains(context.method)) ||
     (context.publishedAction == "agents.read" &&
      ["agents.list", "agents.follow"].contains(context.method)))
};

// The service owns the default fact; Cedar owns which creation selections this purpose permits.
@id("owner-phone.creation-approval")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"sessions.create", resource is NessaPhone::Scope)
when {
    (context has requestedMode && context.requestedMode == "ask") ||
    (!(context has requestedMode) && context.defaultMode == "ask")
};

@id("owner-phone.submission-input")
permit (principal is NessaPhone::Phone, action == NessaPhone::Action::"conversation.input", resource is NessaPhone::Scope)
when { context.linkedFiles == 0 };

// A phone answer may be once. Remembering a permission rule is this action,
// and this purpose does not grant it. A later permit would be the decision
// that a phone may remember; this forbid is that decision today.
@id("owner-phone.remember")
forbid (principal is NessaPhone::Phone, action == NessaPhone::Action::"conversation.remember", resource is NessaPhone::Scope);
