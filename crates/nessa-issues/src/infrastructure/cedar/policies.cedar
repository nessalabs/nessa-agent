// What a thread may read of and do to an issue, and who reads its linked
// GitHub work (nessa-issues, IssuePolicyEvaluator). A thread's facts are its
// place on the issue now and whether the issue is closed. The issue names its
// owner, a `NessaIssues::Owner` (`person:<id>` or `group:<id>`), and its
// organization. A person's own changes are admitted by the product method's
// grant, not here.

// A thread on an issue may read it: its description and timeline. Being
// on it is the only reason a thread sees an issue at all.
@id("issue.thread.read")
permit(principal, action == NessaIssues::Action::"read", resource)
when { context.onIssue };

// A thread on an open issue may post to it: an update, a plan, a question.
@id("issue.thread.post")
permit(principal, action == NessaIssues::Action::"post", resource)
when { context.onIssue && !context.closed };

// Only the lead moves an open issue's status.
@id("issue.thread.move")
permit(principal, action == NessaIssues::Action::"move", resource)
when { context.role == "lead" && !context.closed };

// Only the lead splits an open issue into sub-issues. A sub-issue opens with
// nobody on it: who works it is the person's choice.
@id("issue.thread.split")
permit(principal, action == NessaIssues::Action::"split", resource)
when { context.role == "lead" && !context.closed };

// A person reads an issue's linked GitHub work through the gateway's GitHub
// sign-in only when they are in the issue's owner, in its organization, and
// hold that sign-in: what it reads is theirs.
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

// A person uses an owner's issues (lists, reads, writes, follows them)
// only when they are in that owner, in its organization: their own, or a
// group's in their closure, which is read for every question.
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

// Threads never read GitHub through the issue: they use their own tools.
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
