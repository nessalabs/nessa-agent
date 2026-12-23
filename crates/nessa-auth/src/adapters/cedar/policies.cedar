@id("organization.same")
forbid (
    principal is Nessa::Actor,
    action,
    resource is Nessa::Resource
)
when { principal.organizationId != resource.organizationId };

@id("standing.active_or_integration")
forbid (
    principal is Nessa::Actor,
    action,
    resource is Nessa::Resource
)
when {
    !(context.standing == "active"
        || (context.standing == "not_a_person"
            && (principal.principalKind == "integration" || principal.principalKind == "gateway")))
};

@id("server.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"server.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    (principal.role == "member" || principal.role == "admin") &&
    principal.grants.contains({ action: "server.read", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("credential.manage")
permit (
    principal is Nessa::Actor,
    action in [Nessa::Action::"credential.manage", Nessa::Action::"appCredential.issue"],
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

// An organization's groups are changed by its admins: an active admin who
// manages this gateway's credentials. Which change keeps the groups valid is
// the registry's rule.
@id("group.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"group.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("org.policy.set")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"org.policy.set",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("visitor.statement")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"visitor.statement",
    resource is Nessa::Resource
)
when {
    principal.active &&
    (principal.role == "member" || principal.role == "admin") &&
    principal.grants.contains({ action: "server.read", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("person.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"person.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

// An organization's usage and cost limits belong to its admins: an active
// admin who manages this gateway's credentials. Room in a limit is decided in
// Rust (ADR 803); Cedar decides only who may read and set limits.
@id("usage.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"usage.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("budget.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"budget.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("runtime.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"runtime.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("page.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"page.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("page.publish")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"page.publish",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("page.share")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"page.share",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("copies.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"copies.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("copies.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"copies.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("accountKey.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"accountKey.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("accountKey.manage")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"accountKey.manage",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "admin" &&
    principal.grants.contains({ action: "credential.manage", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("nessa_account.its_person_only")
forbid (
    principal is Nessa::Actor,
    action in [Nessa::Action::"copies.read", Nessa::Action::"copies.manage", Nessa::Action::"accountKey.manage"],
    resource is Nessa::Resource
)
when {
    resource has accountPerson &&
    principal != resource.accountPerson
};

@id("app_credential.owner_only")
forbid (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.issue",
    resource is Nessa::Resource
)
// The owner's desktop window (the provisioned panel surface) is the owner's
// own: Settings issues an installed app its credential from there.
unless {
    resource has ownerMembershipId &&
    (principal.membershipId == resource.ownerMembershipId ||
     (resource has panelMembershipId && principal.membershipId == resource.panelMembershipId))
};

@id("conversation.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"conversation.read",
    resource is Nessa::Resource
)
when {
    principal.active &&
    (principal.role == "member" || principal.role == "admin") &&
    principal.grants.contains({ action: "conversation.read", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("conversation.write")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"conversation.write",
    resource is Nessa::Resource
)
when {
    principal.active &&
    (principal.role == "member" || principal.role == "admin") &&
    principal.grants.contains({ action: "conversation.write", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("environment.serve")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"environment.serve",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "member" &&
    principal.grants.contains({ action: "environment.serve", resourceId: resource.id, organizationId: resource.organizationId })
};

// Which grants a credential may carry at all (`GrantPolicyEvaluator::may_hold`).
// A person, agent or integration may hold anything but serving as an
// environment; a peer gateway may only read what it is granted and serve as an
// environment, never the conversation authority's actions. `context.path` is
// the way the credential comes in: "bootstrap", "product", "app", "provision",
// "recovery", "webhook", or "stored" for one already in the registry.
@id("hold.person")
permit (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    ["human", "agent", "integration"].contains(principal.kind) &&
    ["server.read", "credential.manage", "conversation.read", "conversation.write"].contains(context.action)
};

// Keep the recorded grant readable, including on revoked credentials. This
// rule is only for registry validation; it does not permit issuing or using it.
@id("hold.stored_app_author")
permit (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    principal.kind == "integration" &&
    context.path == "stored" &&
    context.action == "app.author"
};

// An app marker records identity, not a callable request or a grant to a
// Product handler. Generic issuance cannot mint it; app issuance holds only it.
@id("hold.app_identity")
permit (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    context.path == "app" &&
    principal.kind == "integration" &&
    context.action == "app.identity"
};

@id("hold.app_only")
forbid (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    context.path == "app" &&
    (principal.kind != "integration" || context.action != "app.identity")
};

@id("hold.peer")
permit (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    principal.kind == "gateway" &&
    ["conversation.read", "environment.serve"].contains(context.action)
};

// An administrator signed in over the product protocol may not hand out
// administration: only the local operator's offline paths may.
@id("hold.administration")
forbid (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when { context.action == "credential.manage" && context.path == "product" };

// Who a new credential may be issued to (`GrantPolicyEvaluator::may_issue`).
// A peer gateway is never issued one: it is enrolled only by pairing, which
// binds its credential to the key it pinned, and an issued bearer secret
// would be a second way in. The webhook path further restricts members to
// integrations. An admin requires the local operator's path (bootstrap, surface
// provisioning and owner recovery) or a browser window's claim, which the store
// issues only to the principal the desktop window lists chats as, from a login
// code a live operator session minted; never over the product protocol. On
// a hosted gateway the identity provider's sign-in ("external") may also
// create an admin: the provider, not Nessa, decides the role (ADR 1705).
@id("issue.member")
permit (
    principal is Nessa::Recipient,
    action == Nessa::Action::"credential.issue",
    resource is Nessa::Resource
)
when {
    ["human", "agent", "integration"].contains(principal.kind) &&
    principal.role == "member"
};

@id("issue.admin")
permit (
    principal is Nessa::Recipient,
    action == Nessa::Action::"credential.issue",
    resource is Nessa::Resource
)
when {
    ["human", "agent", "integration"].contains(principal.kind) &&
    principal.role == "admin" &&
    ["bootstrap", "provision", "recovery", "window", "external"].contains(context.path)
};

// Outbound registration asks the same credential owner with its issuing path.
// It cannot turn a person, agent or paired peer into a webhook principal, or
// give that credential administration, catalogue, write or serving authority.
@id("hold.webhook_read_only")
forbid (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    context.path == "webhook" &&
    (principal.kind != "integration" || context.action != "conversation.read")
};

@id("issue.webhook_integration")
forbid (
    principal is Nessa::Recipient,
    action == Nessa::Action::"credential.issue",
    resource is Nessa::Resource
)
when { context.path == "webhook" && principal.kind != "integration" };

// Issuance purpose is the original journal fact, not current registration presence.
@id("session.product_origin")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"session.enter",
    resource is Nessa::Resource
)
when {
    principal.active &&
    ["bootstrap", "admin_issue", "device_pairing", "surface_provision", "owner_recovery", "window_issue", "external_sign_in"].contains(principal.issuance)
};

// A registry-proven app can enter only the separate app session. The marker
// establishes identity at this audience; it does not admit any app operation.
@id("session.app_origin")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.enter",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.role == "member" &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId })
};

@id("app_call.shape")
forbid (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
unless {
    resource has appAsks &&
    !resource.appAsks.containsAny(["environment", "linkedFiles"]) &&
    (!resource.appAsks.containsAny(["channel", "fullAccess"]) ||
        (resource has appCapabilities && resource has appMethod &&
            resource.appMethod == "conversation.create" &&
            resource.appCapabilities.contains("allChats"))) &&
    (!resource.appAsks.contains("ownProject") ||
        (resource has appCapabilities && resource has appMethod &&
            ((resource.appMethod == "conversation.create" &&
              resource.appCapabilities.containsAny(["tabs", "allChats"])) ||
             (resource.appMethod == "artifact.save" && resource.appCapabilities.contains("artifacts")) ||
             (resource.appMethod == "tab.open" && resource.appCapabilities.contains("tabs")) ||
             (["issue.create", "issue.list", "issue.read"].contains(resource.appMethod) &&
              resource.appCapabilities.contains("issues"))))) &&
    (!resource.appAsks.contains("otherProject") ||
        (resource has appCapabilities && resource has appMethod &&
            ["issue.create", "issue.list", "issue.read"].contains(resource.appMethod) &&
            resource.appCapabilities.contains("issues") &&
            resource.appCapabilities.contains("allIssues"))) &&
    (!resource.appAsks.contains("webPage") ||
        (resource has appCapabilities && resource has appMethod &&
            resource.appMethod == "tab.open" &&
            resource.appCapabilities.contains("tabs"))) &&
    (!resource.appAsks.contains("startLead") ||
        (resource has appCapabilities && resource has appMethod &&
            resource.appMethod == "issue.create" &&
            resource.appAsks.contains("ownProject") &&
            resource.appCapabilities.contains("issues") &&
            resource.appCapabilities.contains("tabs")))
};

// What an app session may call. The owner approved the app's operations at
// install; each one admits these methods and nothing else, and only for a
// registry-proven app at its own audience. Whose conversation it is stays
// the conversation policy's to decide.
@id("app_call.list")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["list", "readOthers", "allChats"]) &&
    resource.appMethod == "conversation.list"
};

@id("app_call.read")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["read", "readOthers", "allChats"]) &&
    ["conversation.read", "conversation.readEarlier", "conversation.receipt", "conversation.messageStatus"].contains(resource.appMethod)
};

@id("app_call.create")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["create", "allChats"]) &&
    resource.appMethod == "conversation.create"
};

@id("app_call.subscribe")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["subscribe", "readOthers", "allChats"]) &&
    resource.appMethod == "conversation.observe"
};

@id("app_call.stop")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["stop", "allChats"]) &&
    resource.appMethod == "conversation.stop"
};

@id("app_call.send")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.containsAny(["send", "allChats"]) &&
    ["conversation.send", "conversation.steer"].contains(resource.appMethod)
};

@id("app_call.fork")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("allChats") &&
    resource.appMethod == "conversation.fork"
};

@id("app_call.issues")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("issues") &&
    ["issue.create", "issue.list", "issue.read"].contains(resource.appMethod)
};

@id("app_call.artifacts")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("artifacts") &&
    resource.appMethod == "artifact.save"
};

@id("app_call.tabs")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("tabs") &&
    resource.appMethod == "tab.open"
};

@id("app_call.records")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("records") &&
    ["record.list", "record.read", "record.write", "record.delete"].contains(resource.appMethod)
};

@id("app_call.references")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appCapabilities && resource has appMethod &&
    resource.appCapabilities.contains("tabs") &&
    resource.appMethod == "reference.open"
};

// How much one app may keep and run at once, so one runaway app cannot
// crowd out the owner's own work or another app's. The defaults are high,
// to stop a runaway rather than to ration ordinary use: an app keeps at
// most 10000 conversations, and at most 32 of them run at a time. A call
// that would start a 33rd run, or make a 10001st conversation, is refused
// until one ends or is deleted. Tighten them here. The conversation service
// counts the app's own conversations where each create or send takes
// effect, and asks here; the limits are here alone.
@id("app_use.limits")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.use",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appMethod && resource has appConversations &&
    resource has appRunning && resource has appStartsRun &&
    (resource.appMethod != "conversation.create" || resource.appConversations < 10000) &&
    (!resource.appStartsRun || resource.appRunning < 32)
};

@id("paired_device.refused")
forbid (
    principal is Nessa::Actor,
    action in [Nessa::Action::"owner.surface", Nessa::Action::"visitor.statement"],
    resource is Nessa::Resource
)
when { principal.issuance == "device_pairing" };

@id("owner.surface")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"owner.surface",
    resource is Nessa::Resource
)
when { principal.active };
