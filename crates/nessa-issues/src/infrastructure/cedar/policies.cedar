// What a thread may read of and do to an issue (nessa-issues, IssuePolicyEvaluator).
// The facts are the thread's place on the issue now and whether the issue
// is closed. A person's own changes are admitted by the product method's
// grant, not here.

// A thread on an issue may read it: its description and timeline. Being
// on it is the only reason a thread sees an issue at all.
@id("issue.thread.read")
permit(principal, action == Action::"read", resource)
when { context.onIssue };

// A thread on an open issue may post to it: an update, a plan, a question.
@id("issue.thread.post")
permit(principal, action == Action::"post", resource)
when { context.onIssue && !context.closed };

// Only the lead moves an open issue's status.
@id("issue.thread.move")
permit(principal, action == Action::"move", resource)
when { context.role == "lead" && !context.closed };

// Only the lead splits an open issue into sub-issues. A sub-issue opens with
// nobody on it: who works it is the person's choice.
@id("issue.thread.split")
permit(principal, action == Action::"split", resource)
when { context.role == "lead" && !context.closed };

// A person reads an issue's linked GitHub work through the gateway's GitHub
// sign-in only when they hold that sign-in: what it reads is theirs.
@id("issue.person.readGithub")
permit(principal is Person, action == Action::"readGithub", resource)
when { context.holdsSignIn };

// Threads never read GitHub through the issue: they use their own tools.
@id("issue.thread.readGithub")
forbid(principal is Thread, action == Action::"readGithub", resource);
