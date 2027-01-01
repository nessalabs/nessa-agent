@id("scorecard.forbid_cross_org")
forbid (
    principal is NessaScorecard::Caller,
    action,
    resource is NessaScorecard::Target
)
when {
    principal.organization != resource.organization
};

@id("scorecard.forbid_deleted")
forbid (
    principal is NessaScorecard::Caller,
    action,
    resource is NessaScorecard::Target
)
when {
    resource.deleted
};

@id("scorecard.forbid_app_on_decision_helper")
forbid (
    principal is NessaScorecard::Caller,
    action,
    resource is NessaScorecard::Target
)
when {
    principal.kind == "app" &&
    resource.decisionHelper
};

@id("scorecard.forbid_helper_turn")
forbid (
    principal is NessaScorecard::Caller,
    action,
    resource is NessaScorecard::Target
)
when {
    principal.kind == "helper"
};

@id("scorecard.owner_read_chat")
permit (
    principal is NessaScorecard::Caller,
    action in [
        NessaScorecard::Action::"scorecard.overview",
        NessaScorecard::Action::"scorecard.tools",
        NessaScorecard::Action::"scorecard.runs",
        NessaScorecard::Action::"scorecard.rules",
        NessaScorecard::Action::"scorecard.steers.chat"
    ],
    resource is NessaScorecard::Target
)
when {
    principal.kind == "person" &&
    principal.appNamespace == resource.appNamespace &&
    ((resource.ownerKind == "person" && resource.ownerId == principal.id) ||
     (resource.ownerKind == "group" && principal.memberGroups.contains(resource.ownerId)))
};

@id("scorecard.grant_read_chat")
permit (
    principal is NessaScorecard::Caller,
    action in [
        NessaScorecard::Action::"scorecard.overview",
        NessaScorecard::Action::"scorecard.tools",
        NessaScorecard::Action::"scorecard.runs",
        NessaScorecard::Action::"scorecard.rules",
        NessaScorecard::Action::"scorecard.steers.chat"
    ],
    resource is NessaScorecard::Target
)
when {
    principal.kind == "grant_reader" &&
    principal.grantCapabilities.contains("read") &&
    principal has grantBindingOwner &&
    principal.grantBindingOwner == resource.ownerId
};

@id("scorecard.app_read_chat")
permit (
    principal is NessaScorecard::Caller,
    action in [
        NessaScorecard::Action::"scorecard.overview",
        NessaScorecard::Action::"scorecard.tools",
        NessaScorecard::Action::"scorecard.runs",
        NessaScorecard::Action::"scorecard.rules",
        NessaScorecard::Action::"scorecard.steers.chat"
    ],
    resource is NessaScorecard::Target
)
when {
    principal.kind == "app" &&
    ((resource has madeFor && resource.madeFor == principal.id) ||
     (principal has appActsFor &&
      principal.appActsFor == resource.ownerId &&
      principal.appNamespace == resource.appNamespace &&
      principal.appRights.containsAny([
          "sessions.read.everywhere",
          "sessions.change.everywhere"
      ])))
};

@id("scorecard.owner_read_project_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.steers.project",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "person" &&
    principal.appNamespace == resource.appNamespace &&
    resource has projectOwnerKind &&
    resource has projectOwnerId &&
    ((resource.projectOwnerKind == "person" && resource.projectOwnerId == principal.id) ||
     (resource.projectOwnerKind == "group" && principal.memberGroups.contains(resource.projectOwnerId)))
};

@id("scorecard.app_read_project_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.steers.project",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "app" &&
    principal has appActsFor &&
    resource has projectOwnerId &&
    principal.appActsFor == resource.projectOwnerId &&
    principal.appNamespace == resource.appNamespace &&
    principal.appRights.containsAny([
        "sessions.read.everywhere",
        "sessions.change.everywhere"
    ])
};

@id("scorecard.owner_read_everywhere_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.steers.everywhere",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "person" &&
    principal.appNamespace == resource.appNamespace &&
    resource.ownerKind == "person" &&
    resource.ownerId == principal.id
};

@id("scorecard.app_read_everywhere_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.steers.everywhere",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "app" &&
    principal has appActsFor &&
    resource.ownerKind == "person" &&
    principal.appActsFor == resource.ownerId &&
    principal.appNamespace == resource.appNamespace &&
    principal.appRights.containsAny([
        "sessions.read.everywhere",
        "sessions.change.everywhere"
    ])
};

@id("scorecard.owner_send_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.send_steers",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "person" &&
    principal.appNamespace == resource.appNamespace &&
    ((resource.ownerKind == "person" && resource.ownerId == principal.id) ||
     (resource.ownerKind == "group" && principal.memberGroups.contains(resource.ownerId))) &&
    (context.place == "chat" ||
     (context.place == "project" &&
      resource has projectOwnerKind &&
      resource has projectOwnerId &&
      ((resource.projectOwnerKind == "person" && resource.projectOwnerId == principal.id) ||
       (resource.projectOwnerKind == "group" && principal.memberGroups.contains(resource.projectOwnerId)))) ||
     (context.place == "everywhere" &&
      context has catalogueOwnerId &&
      context.catalogueOwnerId == principal.id))
};

@id("scorecard.app_send_steers")
permit (
    principal is NessaScorecard::Caller,
    action == NessaScorecard::Action::"scorecard.send_steers",
    resource is NessaScorecard::Target
)
when {
    principal.kind == "app" &&
    principal has appActsFor &&
    principal.appActsFor == resource.ownerId &&
    principal.appNamespace == resource.appNamespace &&
    principal.appRights.contains("sessions.change.everywhere") &&
    (context.place == "chat" ||
     (context.place == "project" &&
      resource has projectOwnerId &&
      principal.appActsFor == resource.projectOwnerId) ||
     (context.place == "everywhere" &&
      context has catalogueOwnerId &&
      context.catalogueOwnerId == principal.appActsFor))
};
