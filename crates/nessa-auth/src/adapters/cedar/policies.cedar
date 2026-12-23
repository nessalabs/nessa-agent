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

// What a person's own work asks for. Each is a permission of its own: a
// credential that holds one may do that and nothing else.
// `context.permission` is the name of the action being asked.
@id("work.permission")
permit (
    principal is Nessa::Actor,
    action in [
        Nessa::Action::"agents.change",
        Nessa::Action::"artifacts.change",
        Nessa::Action::"docs.change",
        Nessa::Action::"issues.change",
        Nessa::Action::"issues.read",
        Nessa::Action::"organization.change",
        Nessa::Action::"organization.read",
        Nessa::Action::"plugins.change",
        Nessa::Action::"projects.change",
        Nessa::Action::"projects.read",
        Nessa::Action::"records.change",
        Nessa::Action::"sessions.change",
        Nessa::Action::"sessions.read",
        Nessa::Action::"sharing.change",
        Nessa::Action::"sharing.read",
        Nessa::Action::"voice.change",
        Nessa::Action::"window.change",
        Nessa::Action::"window.read"
    ],
    resource is Nessa::Resource
)
when {
    principal.active &&
    (principal.role == "member" || principal.role == "admin") &&
    principal.grants.contains({ action: context.permission, resourceId: resource.id, organizationId: resource.organizationId })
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
    [
        "server.read", "credential.manage", "conversation.read",
        "agents.change", "artifacts.change", "docs.change",
        "issues.change", "issues.read", "organization.change",
        "organization.read", "plugins.change", "projects.change",
        "projects.read", "records.change", "sessions.change",
        "sessions.read", "sharing.change", "sharing.read",
        "voice.change", "window.change", "window.read"
    ].contains(context.action)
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

// `conversation.write` stood for all of a person's own work before each kind of
// work had its own permission. A registry that holds a credential given then
// still opens, so its owner can recover. Nothing asks for the word, and no path
// issues it.
@id("hold.stored_retired")
permit (
    principal is Nessa::Holder,
    action == Nessa::Action::"credential.hold",
    resource is Nessa::Resource
)
when {
    ["human", "agent", "integration"].contains(principal.kind) &&
    context.path == "stored" &&
    context.action == "conversation.write"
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
    resource has appAsks && resource has appRights &&
    !resource.appAsks.containsAny(["environment", "linkedFiles", "otherChat"]) &&
    (!resource.appAsks.contains("webPage") ||
        resource.appRights.containsAny([
            { group: "workspace", access: "change", reach: "own" },
            { group: "workspace", access: "change", reach: "everywhere" }
        ])) &&
    (!resource.appAsks.contains("fullAccess") ||
        resource.appRights.contains({ group: "chats", access: "change", reach: "everywhere" })) &&
    (!resource.appAsks.contains("startChat") ||
        resource.appRights.contains({ group: "chats", access: "change", reach: "everywhere" })) &&
    (!resource.appAsks.contains("startLead") ||
        (resource has appReach && resource.appReach == "own" &&
            resource.appRights.containsAny([
                { group: "chats", access: "change", reach: "own" },
                { group: "chats", access: "change", reach: "everywhere" }
            ])))
};

@id("app_call.right")
permit (
    principal is Nessa::Actor,
    action == Nessa::Action::"appCredential.call",
    resource is Nessa::Resource
)
when {
    principal.active &&
    principal.issuance == "app_issue" &&
    principal.grants.contains({ action: "app.identity", resourceId: resource.id, organizationId: resource.organizationId }) &&
    resource has appRights && resource has appGroup && resource has appAccess && resource has appReach &&
    (resource.appRights.contains({ group: resource.appGroup, access: resource.appAccess, reach: resource.appReach }) ||
     resource.appRights.contains({ group: resource.appGroup, access: "change", reach: resource.appReach }) ||
     resource.appRights.contains({ group: resource.appGroup, access: resource.appAccess, reach: "everywhere" }) ||
     resource.appRights.contains({ group: resource.appGroup, access: "change", reach: "everywhere" }))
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
