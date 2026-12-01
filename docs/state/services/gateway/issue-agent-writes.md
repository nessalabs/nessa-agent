---
id: gateway-issue-agent-writes
title: Take a thread's write to an issue
kind: operation
status: implemented
parent: gateway
summary: The issues store decides each thread write in the transaction that
  writes it, from the thread's open assignment and, for a move, the version
  it read. A write the store took is never answered as a failure, and a
  question's entry always points at a Decision that was kept.
sources:
  - docs/state/tla/services/gateway/IssueAgentWrites.tla
  - crates/nessa-server/src/composition/issue_tools.rs
  - crates/nessa-issues/src/application/service.rs
  - crates/nessa-issues/src/infrastructure/store.rs
model:
  spec: tla/services/gateway/IssueAgentWrites.tla
  config: tla/services/gateway/IssueAgentWrites.cfg
  steps:
    Remove: The person takes the thread off the issue.
    HandLead: The person hands the thread the lead.
    Edit: The person changes the issue.
    Read: The thread reads the issue and its version.
    Send: The thread calls a tool; the service's read refuses a thread it finds off the issue.
    CommitPost: The store appends a post while the thread holds an assignment.
    CommitMove: The store moves status from the version the lead read.
    KeepAsk: The conversation keeps the question as a Decision.
    CommitQuestion: The store appends the question entry pointing at that Decision.
    Lose: The gateway stops mid-call and the answer is lost.
    Answer: The tool answers with an acknowledgement built from fixed-size parts.
diagramLinks: {}
---
# Take a thread's write to an issue

A thread works an issue through the built-in `nessa-issues` tools. The thread
is the relay's session, never an argument, and each call is first admitted
against the thread's live turn
([agent-thread-tools](agent-thread-tools.md)). The service then reads the
issue and refuses a thread it finds off it (`issue_not_found`). That read is
advice. The store decides the write in the transaction that writes it:

- **a post or a question** lands only while the thread still holds an open
  assignment;
- **a move** lands only while the thread is the lead **and** the version it
  read is still current ([issue-lifecycle](issue-lifecycle.md) owns that).

A helper removed between the service's read and the write is refused by the
transaction. Checks come in a fixed order, so a former lead always hears the
same thing: off the issue (`issue_not_found`), then Cedar
(`issue_not_permitted`), then the version (`issue_stale`).

## No write is sent twice for the agent

Nothing in the relay resends a tool call: each call gets a fresh id, and a
call whose turn is gone is not admitted. So there is no replay to dedupe. A
model that decides to call again makes a new write. Two rules keep that
rare: a write the store took is always answered as taken (below), and the
skill tells the agent that when an answer is missing it reads the issue to
see whether the write landed before writing again.

## An answer that cannot fail after the write

Today a post whose whole entry, echoed back, is over the tool's answer limit
is answered `issue_answer_too_large`, though it was written. The agent then
posts again. A write's answer is now an acknowledgement built from
fixed-size parts (`entryId`, `issueId`, `at`), so it always fits.

## Questions are Decisions

A question on an issue is a Decision in the asking thread's conversation, the
same record the Decisions view lists. `ask_on_issue` reads first and refuses
a thread off the issue, then keeps the Decision through the conversation's
own `ask_owner` path, then appends the entry pointing at it, while the thread
still holds an assignment. The Decision's outcome (waiting, decided,
replaced) is read from the conversation, never copied into the issue. A later
`ask_owner` in the same chat replaces it, and the issue's question then reads
as replaced. A conversation keeps its newest 100 Decisions, so an old
question may point at one it no longer holds; the issue shows it as unknown.
If the append is refused, or the gateway stops between the two steps, the
Decision stands as an ordinary chat Decision, and the answer, when there is
one, carries its id.

```mermaid
sequenceDiagram
    participant T as Thread
    participant G as nessa-issues tools
    participant C as Thread conversation
    participant S as Issues store
    T->>G: post_to_issue
    G->>C: admit against the live turn
    G->>S: read, then append if still assigned in the transaction
    S-->>G: entry id, issue id, time
    G-->>T: acknowledgement
    T->>G: ask_on_issue
    G->>S: read, refuse when off the issue
    G->>C: keep the Decision
    G->>S: append question entry pointing at it
    G-->>T: Decision id and entry id
```

## Bounded rule model

The model follows one thread making one call while the person removes it,
hands it the lead or edits the issue, up to three changes, with the gateway
able to stop mid-call. The ghost flags are set from what the store holds
after the step (an entry added while the thread is off the issue, a move
taken from an old version), not from the guard that should prevent it. It
checks `NoWriteOffIssue`, `NoStaleMove`, `CommittedIsReported` and
`QuestionPointsAtAsk`. It checks safety on a finite state space only, not
the Rust code. The negative controls are in
[issues-agents.mjs](../../../../scripts/state-docs/probes/issues-agents.mjs).
