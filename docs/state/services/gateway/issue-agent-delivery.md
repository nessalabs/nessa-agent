---
id: gateway-issue-agent-delivery
title: Hand a person's issue comment to the lead thread
kind: operation
status: implemented
parent: gateway
summary: A comment is owed to the lead assignment open when it was written. The
  issues store owns that debt and moves it when the lead changes; the lead's
  conversation owns whether a turn took the note; a relay in the server's
  composition carries one to the other. A comment is taken at most once, by a
  thread that led the issue when its turn was checked, and every comment ends
  taken, expired, refused or with no lead to tell.
sources:
  - docs/state/tla/services/gateway/IssueAgentDelivery.tla
  - crates/nessa-gateway-work/src/issues/changes.rs
  - crates/nessa-conversation/src/application/service/sending/notes.rs
  - crates/nessa-agent-ports/src/agent_execution/sessions/notes.rs
  - crates/nessa-agent-engine/src/agent_execution/sessions/manager.rs
  - crates/nessa-conversation/src/application/service/sending/host_notes.rs
  - crates/nessa-issues/src/application/outbox.rs
  - crates/nessa-issues/src/infrastructure/outbox.rs
  - crates/nessa-server/src/composition/issue_notes.rs
model:
  spec: tla/services/gateway/IssueAgentDelivery.tla
  config: tla/services/gateway/IssueAgentDelivery.cfg
  steps:
    HandTo: The person hands the lead to a thread; the old lead's row is recalled.
    EndLead: The person takes the lead back or closes the issue; the row is recalled.
    Comment: The comment entry and its outbox row are written in one transaction.
    Pick: The relay reads an owed row and records that the note may be left from now
      on.
    Leave: The relay leaves the note and marks the row, or records a deleted or full
      conversation.
    EndDeadLead: The relay ends a lead whose conversation refused it as deleted.
    Withdraw: The relay settles a recalled row with the old conversation, then moves
      it on.
    Check: A turn's admission asks the store, through the host's note gate, which
      relay notes are still the lead's.
    Take: The turn is accepted and takes the allowed notes still pending.
    Settle: The relay's sweep ends a left row whose note was taken or expired, or marks
      it dead when its conversation is deleted.
    Expire: A pending note waits a day with no turn a person starts.
    Delete: The thread's conversation is deleted with its notes and the records of
      their takes.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-11-30T01:04:30.926Z
  config: tla/services/gateway/IssueAgentDelivery.cfg
  modelDigest: b79e7153cb77c993f94afd88074f39d25f8596eeb516c3fe2987621d01f10160
  states: 684
  held:
    - TypeOK
    - NoDoubleDelivery
    - TakenOnlyByCheckedLead
    - DropOnlyWithoutLead
    - ExpiredNeverReowed
    - DoneMeansTaken
    - NoLostDelivery
  broke: []
  unchecked: []
---
# Hand a person's issue comment to the lead thread

When the person comments on an issue, the lead thread hears it as a
**next-turn note**: it waits in the thread's conversation and rides along
with the next turn a person starts there. It starts no turn of its own;
the turn that starts a new lead's work is its brief
([issue-lead-brief](issue-lead-brief.md)).

Three parts, each with one job:

- **The issues store** owns *who the comment is owed to*. Each person comment
  gets an outbox row naming the lead **assignment** open when the comment
  was written, in the comment's own transaction. An assignment, not a
  thread: handing the same thread the lead again later is a new assignment.
  Every transaction that ends that assignment recalls the row.
- **The thread's conversation** owns *whether a turn took the note*: pending,
  taken by a turn, or retired (expired, or withdrawn). A take and a withdraw
  are decided by that one writer. The store never keeps a copy of
  "delivered"; when it needs to know, the relay asks.
- **The relay**, in the server's composition (`nessa-server`), carries rows
  to conversations and the conversations' answers back to rows. The
  conversation crate never calls the issues crate: it asks a generic
  host **note gate**, bound by the server the way note authors are bound.

## Only the host can make an issue note

A relay note is marked by the host, not by a request id a client chooses. The
relay leaves it through a host-only conversation method that stamps a
**host mark** (`{kind: "issue", issue, entry, assignment}`) on the note
record. No wire method can set or forge it. Only marked notes go to the note
gate; every other note keeps today's author checks unchanged. The mark is
also the note's identity: the same mark again is the same note, so leaving
it again after a crash finds it there, whatever its text.

The note text is built only from values that never change (issue number and
id, entry id, the comment body cut to fit a note with a pointer to
`read_text`), so a second leave is the same request, not a conflict.

## What happens today, and why it changes

`issues.addComment` writes the comment, then reads the issue again, and leaves a
note in whatever lead that second read found. A note that cannot be left is
only logged. So a note is never left if the gateway stops in between, the
note quota is full, or the comment is longer than a note may be (comments go
to 16 KiB, notes to 8 KiB). A note left in a lead that is then handed off
stays there and is taken by the old lead's next turn. The new lead never
hears it.

## The flow

```mermaid
sequenceDiagram
    participant P as Person
    participant S as Issues store
    participant R as Relay
    participant A as Old lead conversation
    participant B as New lead conversation
    P->>S: issues.addComment
    S->>S: entry and row owed to assignment a1, one transaction
    R->>S: pick owed row
    R->>A: leave marked note for entry at a1
    R->>S: row left at a1, only if still owed to a1
    P->>S: hand off to B
    S->>S: open a2 and recall the a1 row, one transaction
    R->>A: withdraw the a1 note if still pending
    alt taken by a turn of A
        R->>S: row done
    else expired in A
        R->>S: row ended
    else A deleted after a note may have been left
        R->>S: row ended
    else withdrawn, absent, or A deleted before any leave
        R->>S: row owed to a2
        R->>B: leave marked note for entry at a2
    end
    B->>S: turn admission asks the note gate about a2
    S-->>B: a2 is the open lead
    B->>B: turn takes the note
```

The relay looks for due rows once a second, at most eight at a time
(leaving a note opens the thread's agent, so a burst of comments is
bounded), and once a minute asks about rows left an hour ago. Rows wait in
the store, so a restart loses none: the relay picks them up where they
stand, and at startup it ends every open lead whose conversation is gone.

A turn's admission asks the note gate about each pending marked note: is its
assignment still the open lead? The conversation retires the ones refused,
as it already retires a grant's note whose permission is gone. That check
keeps an old lead from taking a note before the relay's withdraw reaches it.

One window stays open: the check says yes, the hand-off lands, then the turn
is accepted. The old lead takes the note at the moment of the hand-off, as if
the hand-off had come a moment later. The comment is still taken once: the
withdraw then finds it taken and ends the row. Anything that thread writes
to the issue afterwards is refused by the store
([issue-agent-writes](issue-agent-writes.md)).

### Edge cases

| Case | What happens |
| --- | --- |
| Two comments at once | Two rows and two notes. They share the conversation's quotas (8 notes per turn, 20 per minute per author, 1024 for the conversation's life), and order is not kept: a backoff can deliver the second first. Each note names its entry. |
| Comment with no lead | No row. The next lead reads the timeline. |
| Lead stopped or archived | Still the lead. The note waits for the next turn a person starts. |
| Lead never gets a person's turn | A note rides only on a turn a person starts while the agent is idle. A lead driven by other threads or by auto-pick never takes it, and after a day it expires. This is a limit of next-turn notes, by the owner's choice. |
| Note expires | The relay's sweep ends the row. A later hand-off never sends it again. The comment stays in the timeline. |
| Lead conversation deleted | Nothing tells the store. The relay finds out: a leave, a withdraw or the sweep is refused as deleted, and the relay ends that lead in the store, guarded by its assignment id, which recalls the row. A startup sweep also ends leads whose conversation is gone. Deletion erases the records that said whether a turn took the note, so the row says whether a note may have been left there: it is set before each leave, so a crash after the leave still counts. A row like that ends, and the comment stays in the timeline. Owing it again could hand it to a second turn. A row that never had a leave is owed to the open lead. |
| Gate withdrew a left note | The old lead's turn found its assignment no longer open, so the hand-off already recalled the row. The sweep leaves it alone, and the recall owes it on. Every end the relay writes holds only while the row is still in the state and assignment it read. |
| Conversation has 1024 notes | A new note is refused for good. The row ends; the comment is in the timeline. |
| Author past 20 notes a minute | The row stays owed with its next attempt time on the row, so a restart keeps the backoff and one row never holds up the rest. |
| Hand-off after the relay picked the row | The relay still leaves the note, but its mark lands only while the row is owed to that assignment, so the recall stands. The stray note is refused at its thread's next check. |
| Lost confirm after a take | The sweep reads the note's state and ends the row. |

## Bounded rule model

The model follows one comment, two threads, two lead assignments and one
conversation deletion. The relay's steps are split where a crash or a race
can fall between them, and a turn's check is apart from its take. A relay
told to wait by the rate returns to the state before it picked the row, and a
turn not accepted after its check leaves states reached anyway, so neither
is a separate step. Taking the lead back is bounded to after the last
hand-off. Two comments would share only the quotas, modelled as the refused
leave.

It checks that no comment is taken twice (`NoDoubleDelivery`); that every
take was allowed while the store's open assignment, recorded at the check,
was the note's own (`TakenOnlyByCheckedLead`); that a row is dropped only
when no lead is open (`DropOnlyWithoutLead`); that an expired comment is
never owed again (`ExpiredNeverReowed`); that a row is done only after a take
(`DoneMeansTaken`); and that once the relay and the started turns can do
nothing more, the comment is taken, expired, refused or dropped with no
lead, or pending in the open lead (`NoLostDelivery`). "Can do nothing more"
is TLC's `ENABLED` of the relay and turn steps, so a step a broken model
leaves out cannot hide a stuck row. It checks safety on a finite state space
only, not the Rust code. The negative controls are in
[issues-agents.mjs](../../../../scripts/state-docs/probes/issues-agents.mjs).
