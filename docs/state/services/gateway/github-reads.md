---
id: gateway-github-reads
title: GitHub reads
kind: statechart
status: implemented
sourceRevision: "ee51008bb84a0d41bfb67b92d1a4cf2ea990b413"
summary: An admitted agent turn can read GitHub metadata without receiving
  Nessa's sign-in.
parent: gateway
sources:
  - crates/nessa-server/src/composition/github_tools.rs
  - crates/nessa-server/src/composition/github.rs
  - crates/nessa-server/src/composition/local_auth.rs
  - crates/nessa-github-access/src/connections.rs
  - crates/nessa-github-access/src/ports.rs
  - crates/nessa-github/src/application/ports.rs
  - crates/nessa-github/src/domain/repository.rs
  - crates/nessa-github-https/src/api.rs
  - crates/nessa-github-access/tests/sign_in/reads.rs
  - crates/nessa-github-access/tests/sign_in/read_http.rs
diagramLinks: {}
diagramDetails: []
model:
  spec: tla/services/gateway/GithubRead.tla
  config: tla/services/gateway/GithubRead.cfg
modelCheck:
  sourceRevision: "25f1e3526bd9dda8668c299bf7e40e5bdf22e28f"
  checker: tlc-1.7.4
  date: 2026-11-03T03:28:19.875Z
  config: tla/services/gateway/GithubRead.cfg
  modelDigest: 1e51020021ee7a90265b81d2fe7e21c9d34d7f716c39922c21f2f96888b81976
  states: 15
  held:
    - CapturedIdentity
    - RefusalHasNoAnswer
  broke: []
  unchecked: []
---
# GitHub reads

An agent can ask the gateway for repository, issue or pull request metadata.
The gateway checks the source turn and performs the read with the current GitHub
sign-in. The agent receives bounded data, without Nessa's bearer token or git
credential helper. Raw `gh`, `git clone` and `git push` no longer receive Nessa's
credentials. Separately configured machine credentials have their own boundary.

The same broker answers one more fixed read, for a project that takes its issues
from a repository ([issue lifecycle](issue-lifecycle.md)): a page of that
repository's open issues, oldest first, at most ten pages of fifty. A person's
`issues.syncSource` asks for it, not an agent. It is a GET like the others and follows
the chart below; only its answer may be larger.

The desktop's GitHub issues page asks for fixed reads of its own: each
repository's open and closed issues and pull requests for the feed, the rest of
a repository's issues a page of fifty at a time (`github.listIssues`), and what
one issue or pull request says (`github.getDescription`). They are GETs for the
person, with no source turn to admit, and share the sign-in's budget and answers
([GitHub budget](github-read-budget.md)).

One pull request is read the same way: what it says, its reviews, checks and whether
it can be merged (`github.getPull`), and the files it changes thirty at a time
(`github.listPullFiles`). A chat's card asks which pull request its branch is in
(`github.findPull`): the branch's 20 pull requests changed last, its open ones when
that page is full and holds none, then the chosen one with its checks.
Merging it (`github.mergePull`) and making an issue
(`github.createIssue`) are a person's writes, outside this chart: rules WORKAREA-048
and 049 in [the work area](../../../../design/features/gateway/work-area.md).

An agent reads the files a pull request changes with `read_pull_changes`, a part at
a time, and saves a guide to them with `set_pull_guide`. The gateway reads the
whole pull request again before it keeps a guide, so one written for older commits
is refused ([the check](change-guide-check.md)), and so is one for a pull request
with more files than GitHub lists. Each of those GETs follows the
chart below. The guide stays on this machine: no write goes to GitHub.

This chart follows one brokered read. It starts after parsing the fixed operation
and repository arguments; invalid input is refused before source admission.

```mermaid
stateDiagram-v2
    [*] --> Admission: valid fixed read requested
    Admission --> Refused: live source turn not admitted
    Admission --> Waiting: Cedar admits source
    Waiting --> Cancelled: stop observed or stop sender closes
    Waiting --> Refused: vault unavailable or generation replaced
    Waiting --> Dispatch: generation gate acquired and sign-in current
    Dispatch --> Cancelled: stop observed before adapter polling
    Dispatch --> Reading: authenticated fixed-path GET
    Reading --> Cancelled: stop observed / drop local HTTP future
    Reading --> Refused: response belongs to departed vault generation
    Reading --> Failed: GitHub or bounded response refused
    Reading --> Answered: bounded data in current generation
    Answered --> [*]
    Failed --> [*]
    Refused --> [*]
    Cancelled --> [*]
```

## Cancellation and disconnect

The connection owner serializes reads and sign-in changes within one vault
unlock generation. A queued cancelled call settles without waiting for an older
GET and without dispatching another request. If stop and the gate or adapter
answer are ready together, the read-only tool gives stop priority. An answer
already returned to its caller is not changed by a later stop.

Disconnect in the same generation waits for an uncancelled local read. Stopping
an in-flight read drops its HTTP future and frees that gate. A GET already sent
may have reached GitHub; cancelling the local wait does not undo a remote request.
The loopback regression holds a real HTTP response open, cancels the queued and
active reads, then checks Disconnect and local socket closure.

## Vault and event ownership

A new unlock owns a separate gate and does not wait on an old-generation GET.
Queued old reads cannot borrow its sign-in, and old responses are refused after
a generation change. The encrypted vault entry and the live-event relay remain
owned by their existing services. A plaintext sign-in file is removed, not imported.
Product Disconnect retains its live-event cleanup before forgetting the sign-in.
See [the local vault](local-vault.md) and [the GitHub design and ordering tables](../../../design/github-connect.md).

This is read-only credential containment. It adds no brokered writes. The
token's only durable copy is the passphrase-sealed vault entry: a same-user
command that opens that file does not obtain the token bytes, and a plaintext
`sign-in.json` is deleted rather than imported
([1195](../../../adr/done/1195-isolate-github-sign-in.md)). This paragraph is
that storage boundary. The read chart above was not re-walked, so
`sourceRevision` stays on the broker checkpoint.

## Review scope

The checkpoint covers the broker, generation gate, response fencing, composition
and the named regression tests at the source revision above. It does not advance
unrelated vault, relay, or conversation checkpoints. Executed check results and
remaining environment limits are recorded in [the credential evidence](../../../../verification/desktop/evidence/github-credential/README.md).

## Bounded rule model

Owns one brokered read's captured vault generation, stop-priority gates and stale response refusal. Replacement after an already returned answer does not retract it. Cedar source admission, response schema bounds and GitHub sign-in mutation lifecycle are separate obligations. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `crates/nessa-github-access/src/connections.rs`.
