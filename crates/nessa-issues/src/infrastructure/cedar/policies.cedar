
@id("issue.thread.read")
permit(principal, action == NessaIssues::Action::"read", resource)
when { context.onIssue };

@id("issue.thread.post")
permit(principal, action == NessaIssues::Action::"post", resource)
when { context.onIssue && !context.closed };

@id("issue.thread.move")
permit(principal, action == NessaIssues::Action::"move", resource)
when { context.role == "lead" && !context.closed };

@id("issue.thread.split")
permit(principal, action == NessaIssues::Action::"split", resource)
when { context.role == "lead" && !context.closed };

@id("issue.person.readGithub")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"readGithub",
    resource is NessaIssues::Issue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    context.holdsSignIn
};

@id("issue.person.use")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"use",
    resource is NessaIssues::Issue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("issue.person.share")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"share",
    resource is NessaIssues::Issue
)
when {
    !(context has grantee &&
      context.grantee.kind == "person" &&
      principal in context.grantee.owner) &&
    principal in resource.owner &&
    principal.organization == resource.organization
};

@id("issue.share.read")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"readShared",
    resource is NessaIssues::Issue
)
when {
    principal in context.share.subject &&
    context.share.capabilities.contains("read") &&
    principal.organization == resource.organization &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("issue.share.comment")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"commentShared",
    resource is NessaIssues::Issue
)
when {
    principal in context.share.subject &&
    context.share.capabilities.contains("comment") &&
    principal.organization == resource.organization &&
    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)
};

@id("issue.thread.readGithub")
forbid(principal is NessaIssues::Thread, action == NessaIssues::Action::"readGithub", resource);

@id("issue.person.readProviderReviews")
permit(
    principal is NessaIssues::Person,
    action == NessaIssues::Action::"readProviderReviews",
    resource is NessaIssues::Issue
)
when {
    principal in resource.owner &&
    principal.organization == resource.organization &&
    context.registration != "00000000-0000-0000-0000-000000000000" &&
    context.sourceVersion > 0
};
