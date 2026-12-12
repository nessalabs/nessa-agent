---
id: gateway-named-file-nudge
title: Ask the agent to show a file its reply names
kind: statechart
status: proposed
parent: gateway
summary: When the settled-turn observer reports a chain the chat's owner
  started, that ended Completed with no question waiting, and its final reply
  names a regular file inside the chat's folder that is not among the resolved
  paths of the chain's own publish_file calls, the gateway queues one Nessa
  input nudge-{settled execution} asking the agent to publish it; the condition
  is decided again under the submission lock, a nudge lost in a crash is
  dropped, and the gateway publishes nothing itself.
sources:
  - crates/nessa-conversation/src/application/service/thread_reports.rs
  - crates/nessa-conversation/src/application/service/background_tasks.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/turn_origins.rs
  - crates/nessa-sdk/src/domain/agent_execution/prompts/value_objects/app_message.rs
  - crates/nessa-conversation/src/application/publish_file.rs
sourceRevision: "3e7d8acc85e0fc00b159ea2148017ab4954d2ec8"
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Given
    section: Settled
  - diagram: 0
    edge:
      from: Given
      to: Checked
      label: in scope, a file inside the folder, not among the chain's publish_file
        paths, nothing newer
    section: The check
  - diagram: 0
    edge:
      from: Given
      to: Done
      label: a check fails
    section: The check
  - diagram: 0
    edge:
      from: Checked
      to: Queued
      label: under the submission lock nothing newer and no input under
        nudge-{execution}
    section: Queueing
  - diagram: 0
    edge:
      from: Checked
      to: Done
      label: stale (dropped, audited), or the input is already held
    section: Queueing
  - diagram: 0
    edge:
      from: Checked
      to: Lost
      label: gateway restarts
    section: Restart
model:
  spec: tla/services/gateway/NamedFileNudge.tla
  config: tla/services/gateway/NamedFileNudge.cfg
modelCheck:
  sourceRevision: "3e7d8acc85e0fc00b159ea2148017ab4954d2ec8"
  checker: tlc-1.7.4
  date: 2026-12-12T11:19:19.197Z
  config: tla/services/gateway/NamedFileNudge.cfg
  modelDigest: 6298ee87920e1349b9a55322fed406fcefd33f3d0062fec030292c64aad49354
  states: 749
  held:
    - OneNudgePerChain
    - NoNudgeForANudge
    - OnlyOwnerStartedTurns
    - OnlyCompleted
    - NotWhileQuestionWaits
    - NotAfterPerson
    - NotAfterLeaseChange
    - NamesOnlyUnpublishedInFolder
    - ReadsTheFinalReply
    - NudgesEveryNamedFile
  broke: []
  unchecked: []
---
# Ask the agent to show a file its reply names

An agent sometimes writes a file and says so in its reply ("the report is in
`report.md`") without calling `publish_file`. The person then has a path, not
a card. When that happens the gateway asks the agent, in one short Nessa
turn, to publish the file it named. The agent publishes it with its own
`publish_file`, under its own admission, lease, Cedar check and audit. The
gateway itself never publishes: who may see what stays the agent's ordinary
publish rules.

The nudge owns no fact of its own. When a chain settled comes from the
settled-turn observer; who started the chain, how it ended and whether a
question waits come from the chain's saved records; what the chain published
comes from its own `publish_file` calls. The nudge only reads them.

The chart follows one turn chain of one chat. Its identity is the chain's
settled execution: the execution id of the chain's last invocation.

```mermaid
stateDiagram-v2
    [*] --> Given: the settled-turn observer gives the chain / final reply read
    Given --> Checked: in scope, a file inside the folder, not among the chain's publish_file paths, nothing newer
    Given --> Done: a check fails
    Checked --> Queued: under the submission lock nothing newer and no input under nudge-{execution}
    Checked --> Done: stale (dropped, audited), or the input is already held
    Checked --> Lost: gateway restarts
    Queued --> [*]
    Done --> [*]
    Lost --> [*]
```

Status: proposed. Nothing on this page is built yet.

## Settled

"Settled" has one source: a settled-turn observer in nessa-conversation,
extracted from thread reports' look (`look_for_reports`, `SETTLING_LOOKS`,
`watched()` and `reply()` in `thread_reports.rs`). Thread reports and the
nudge both subscribe to it; there is no second watcher.

The nudge does not take its own `after_invocation` hook as the settle. That
hook runs before the invocation's settlement is saved, and a successor
invocation (a resumed turn) can still follow it, so the reply read there is
not always the chain's last. The observer reads the saved records, follows a
resumed turn to its successor, and gives the chain only when its settlement
is saved. The final reply is the visible text after the last tool step of
the chain's last invocation, read by the same `reply()`.

The observer may give one settled chain more than once (two looks that both
see it settled); the fixed execution id below makes that harmless.

## The check

All of these hold, or the chain is Done with no nudge:

1. **In scope (v1).** The chat's owner started the chain: its saved turn
   origin is `Person`. Not a person the chat is shared with (`Grant`), not
   an agent or a thread report (`Agent`), not an internal input such as a
   background command's outcome (`Internal`), not an event, auto-pick or app
   input, and not a nudge (`Nudge`, new). The chain ended `Completed`, not
   stopped, failed or cut off by a limit. No question waits for the person.
   Everything else gets no nudge in v1.
2. **A file inside the folder.** `FolderFiles` resolves the path to a regular
   file inside the chat's folder, with its own canonicalising; `~/` is not
   expanded. A chat with no folder on this gateway is skipped.
3. **Not among the chain's own publishes.** The resolved path is not among
   the resolved paths of the chain's own `publish_file` calls, read when the
   check runs. The comparison is by resolved path, never by artifact name: a
   publish that gave the file another name still counts, and another file
   published under the same name does not. A publish that was in flight
   when the chain settled and has landed since is seen here. One that lands
   after the check is not, and the agent then finds it already shown when it
   reads the nudge.
4. **Nothing newer.** No person input was queued since the settle, and the
   lease is the one the chain ran under. This read only saves work; the
   decision that holds is made under the submission lock, below.

Up to 4 names that pass go into one nudge.

## Queueing

The gateway queues one input with a typed `Writer::Nudge { initiation }`,
which copies the settled chain's saved initiation and caller (in v1 scope,
the owner). Its execution id is `nudge-{settled execution}`, so the held
invocation is the receipt, as `background-{id}` is for a background
outcome. The turn's origin is `TurnOrigin::Nudge` and its audit cause
`named_file`. The text reads "You named report.md in your reply. Show it with
publish_file and refer to it by name."; the transcript shows a quiet Nessa
line, "Asked to show report.md", the way background outcomes render.

Under the conversation's submission lock (`mode_changes().lock`), in one
step:

- **Stale.** A person input queued since the settle, or a lease other than
  the chain's, drops the nudge, and the drop is audited. This is decided
  under the lock, not only at the check, because the person can queue an
  input between the two.
- **Already held.** When the session already holds an input under
  `nudge-{settled execution}`, the answer is that input and nothing is
  queued.
- Otherwise the input is queued.

## Restart

A gateway restart drops the nudge's progress in memory, and the observer
does not give a chain that settled before the start again. A nudge that was
given or checked but not yet queued is lost: no nudge is made for that
chain. This is a stated loss, not a repair; the person still has the reply
that names the file. A nudge already queued survives in the session.

## Rules the model checks

The model follows one chain and one path its reply names, in three parts
chosen once so each fits the state bound: the scope (who started the chain,
its outcome, a waiting question); the file (a regular file inside the
folder, a path outside it, a chat with no folder; the chain published the
path, under its file name or another, or published another file under the
same name; a publish in flight); and the timing (a successor invocation
after the hook, a person input, a lease change, a restart, the observer
giving the chain twice, the publish landing late).

| Rule | Meaning |
|---|---|
| `OneNudgePerChain` | At most one nudge is queued for one chain, however often the observer gives it. |
| `NoNudgeForANudge` | A nudge turn is never nudged. |
| `OnlyOwnerStartedTurns` | Only a chain the chat's owner started is nudged: not a shared person's, an agent's, a report's, an internal input's or an event's. |
| `OnlyCompleted` | Only a chain that ended `Completed` is nudged. |
| `NotWhileQuestionWaits` | No nudge while a question waits for the person. |
| `NotAfterPerson` | No nudge is queued once a person input was queued since the settle. |
| `NotAfterLeaseChange` | No nudge is queued once the lease changed since the settle. |
| `NamesOnlyUnpublishedInFolder` | A nudge names only a file inside the chat's folder that the chain had not published when it settled. |
| `ReadsTheFinalReply` | The nudge read the chain's final reply: no invocation followed it. |
| `NudgesEveryNamedFile` | A settled chain in scope whose reply names an in-folder file the chain never published, with nothing newer, is nudged, unless a restart dropped it. |

Each negative control in
[named-file-nudge.mjs](../../../../scripts/state-docs/probes/named-file-nudge.mjs)
removes one check and breaks a rule: a nudge of a nudge turn, of a shared
person's turn, of an agent- or report-started turn and of an internal
input's turn; a nudge after Stop and after a failure; a nudge while a
question waits; the folder test, and the folder test that forgets a chat
with no folder; not reading the chain's publishes; comparing artifact names
instead of resolved paths; the person input and the lease decided only at
the check, not under the submission lock; a fresh id each time instead of
`nudge-{settled execution}`; and the invocation hook taken as the settle
instead of the observer.

The model leaves out the reply's text (one path stands for up to 4, which go
into the one nudge), what the agent does with the nudge (its own
`publish_file`, with its own rules), the audit rows, and the eval that counts
nudges. It makes no progress claim.

## Further reading

- [Publish a file to Outputs](attachments/publish-a-file-to-outputs.md): the
  publish the agent makes when nudged.
- [Artifact ids and versions](artifact-versions.md): the records the check
  reads.
