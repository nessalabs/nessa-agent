---
id: gateway-named-file-nudge
title: Ask the agent to show a file its reply names or its turn created
kind: statechart
status: implemented
parent: gateway
summary: When the settled-turn observer reports a chain the chat's owner
  started, that ended Completed with no question waiting, and its final reply
  names, or its own file tools created as a markdown or HTML file, a regular
  file inside the chat's folder that is not among the resolved paths of the
  chain's own publish_file calls and whose bytes are not a version of
  an artifact in the chat, the gateway queues one Nessa input nudge-{settled
  execution} asking the agent to publish it; the condition is decided under the
  submission lock, the first decision for a chain is audited and stands, a nudge
  lost in a crash is dropped, and the gateway publishes nothing itself.
sources:
  - crates/nessa-conversation/src/application/service/sending/settled_turns.rs
  - crates/nessa-conversation/src/application/ports.rs
  - crates/nessa-projection/src/projection.rs
  - src/conversation/model/named-file-nudge.ts
  - src/desktop/workspace/adapters/gateway/gateway-views.ts
  - crates/nessa-conversation/src/application/service/sending/named_file_nudge.rs
  - crates/nessa-conversation/src/application/service/sending/thread_reports.rs
  - crates/nessa-conversation-stores/src/infrastructure/named_file_nudge_audit.rs
  - crates/nessa-conversation-stores/src/infrastructure/folder_files.rs
  - crates/nessa-session-view/src/nudge.rs
  - crates/nessa-conversation/src/application/service/sending/background_tasks.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/sending/submit.rs
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
  - crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/app_message.rs
  - crates/nessa-conversation/src/application/publish_file.rs
sourceRevision: "c1968f862450edd853740b85230c2bc9b91b1b51"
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
        paths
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
      label: under the submission lock not yet decided, no person input, the same
        lease, not already shown, and no input under nudge-{execution}
    section: Queueing
  - diagram: 0
    edge:
      from: Checked
      to: Done
      label: stale or already shown (audited), or the input is already held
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
  sourceRevision: "b96fca371f06f3aaeb106f894a5dc00ec487ebc7"
  checker: tlc-1.7.4
  date: 2026-12-13T08:45:37.505Z
  config: tla/services/gateway/NamedFileNudge.cfg
  modelDigest: b4c04c79833357ede98b32c5294079f0b69abe90403e04ba8f8b23b9ac0635a2
  states: 898
  held:
    - OneNudgePerChain
    - NoNudgeForANudge
    - OnlyOwnerStartedTurns
    - OnlyCompleted
    - NotWhileQuestionWaits
    - NotAfterPerson
    - NotAfterLeaseChange
    - NamesOnlyUnpublishedInFolder
    - OnlyCandidates
    - NotAlreadyShown
    - ReadsTheFinalReply
    - NudgesEveryNamedFile
  broke: []
  unchecked: []
---
# Ask the agent to show a file its reply names or its turn created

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
comes from its own `publish_file` calls; what the chat already shows comes
from the artifact store: every version of each artifact the chat links to. The nudge only
reads them. Who sent a turn, and so whether "a person spoke", is the turn
origins' reading (`turn_origins.rs`), never the sender alone. Its one fact of
its own is its decision for a chain, written once to the named-file audit
(`queued`, `not_queued`, `already_shown`, `person_spoke` or `lease_changed`),
so a person or an eval can see why a chain was or was not asked about. The
gateway is that record's initiator, for the person the chain acted for
(`onBehalfOf`). The nudge turn's input is Nessa's (sender `Internal`), sent
under the chain's own saved initiation and caller so it runs with the chat's
own access; its turn-origin record therefore names that person as the
initiator, with origin kind `nudge` and cause `named_file` saying the gateway
sent it. Ids under `nudge-` are the nudge's alone: any other writer's
submission under one is refused as invalid input, so the window may read an
input under such an id as Nessa's ask.

The chart follows one turn chain of one chat. Its identity is the chain's
settled execution: the execution id of the chain's last invocation.

```mermaid
stateDiagram-v2
    [*] --> Given: the settled-turn observer gives the chain / final reply read
    Given --> Checked: in scope, a file inside the folder, not among the chain's publish_file paths
    Given --> Done: a check fails
    Checked --> Queued: under the submission lock not yet decided, no person input, the same lease, not already shown, and no input under nudge-{execution}
    Checked --> Done: stale or already shown (audited), or the input is already held
    Checked --> Lost: gateway restarts
    Queued --> [*]
    Done --> [*]
    Lost --> [*]
```

## Settled

"Settled" has one source: a settled-turn observer in nessa-conversation,
in `settled_turns.rs`, extracted from thread reports' look (`SETTLING_LOOKS`,
`in_record`, `settled()` and `reply()`). One `SettledTurnHook` per opening
wakes both thread reports and the nudge; there is no second watcher.

The nudge does not take its own `after_invocation` hook as the settle. That
hook runs before the invocation's settlement is saved, and a successor
invocation (a resumed turn) can still follow it, so the reply read there is
not always the chain's last. The observer reads the saved records, follows a
resumed turn to its successor, and gives the chain only when its settlement
is saved. The final reply is the visible text after the last tool step of
the chain's last invocation, read by the same `reply()`.

The observer may give one settled chain more than once (two looks that both
see it settled). The first decision committed for a chain stands: a later
look finds it under the lock and does nothing, so a file whose bytes changed
between two looks is not decided twice, and the fixed execution id below
makes a second queue impossible.

## The check

All of these hold, or the chain is Done with no nudge:

1. **In scope (v1).** The chat's owner sent the chain's first invocation:
   its saved turn origin is `Person`. A usage-limit continuation is a chain
   of its own, with origin `Continued`, and is not asked about. Not a person the chat is shared with (`Grant`), not
   an agent or a thread report (`Agent`), not an internal input such as a
   background command's outcome (`Internal`), not an event, auto-pick or app
   input, and not a nudge (`Nudge`, new). Not in a chat that shows only what
   its agent posts ([turn posts](turn-posts.md)): the reply that names the file
   may not show. The chain ended `Completed`, not
   stopped, failed or cut off by a limit. No question waits for the person.
   Everything else gets no nudge in v1.
2. **A candidate.** The path is named in the final reply, or the chain's own
   completed edit-kind tool calls report it with no old text, no earlier
   tool call in the conversation's saved record touched a path that
   `FolderFiles` resolves to the same file, and `media_type_for`, the one
   owner of a published file's type, makes both the written path and the
   file it resolves to a document or a page. A call touched every path any
   of its updates reported. Every earlier path is resolved; past 1024 of
   them nothing counts as created. No clock
   or file time is read, so "created" means exactly this record condition.
   Claude must read a file before its `Write` overwrites it, and that read is
   the earlier touch that keeps an overwritten file out; an agent that
   overwrites a file it never read with a write reported as having no old
   text makes the file look created, which costs at most one extra ask. A
   file the chain only edited, or created with another extension, is a
   candidate only when the reply names it. A created
   file is written in the nudge by its path inside the chat's folder, and
   created files come before named ones in the four names. The decision
   record says, beside each name, whether it was named or created.
3. **A file inside the folder.** `FolderFiles` resolves the path to a regular
   file inside the chat's folder, with its own canonicalising; `~/` is not
   expanded. A chat with no folder on this gateway is skipped. A name the
   nudge's text cannot quote (a backtick or a line break in it) is never a
   candidate.
4. **Not among the chain's own publishes.** The resolved path is not among
   the resolved paths of the chain's own `publish_file` calls, read when the
   check runs. The comparison is by resolved path, never by artifact name: a
   publish that gave the file another name still counts, and another file
   published under the same name does not. A publish that was in flight
   when the chain settled and has landed since is seen here. One that lands
   after the check is not, and the agent then finds it already shown when it
   reads the nudge. When every named file is among them, the decision is
   `already_shown`, made here, before the lock: it rests only on the chain's
   own saved records, which nothing after the settle changes.

The current bytes of each file that passes are read now, for the check under
the lock. Up to 4 names that pass go into one nudge.

## Queueing

The gateway queues one input with a typed `Writer::Nudge(initiation)`,
which copies the settled chain's saved initiation and caller (in v1 scope,
the owner). Its execution id is `nudge-{settled execution}`, so the held
invocation is the receipt, as `background-{id}` is for a background
outcome. The turn's origin is `TurnOrigin::Nudge` and its audit cause
`named_file`. The text, built in `nessa-protocol` so the desktop reads it with
the same rule, reads "[Unshown files] Your turn wrote or named `report.md` but did not
show them. Show each with publish_file, then refer to it by its name. Do not
repeat the rest of your reply."; the transcript shows a quiet Nessa line,
"Asked to show report.md", in place of that text.

Under the conversation's submission lock (thread admission, admission and
`mode_changes().lock`, in the order scheduled messages take them), in one
step:

- **Already held.** When the session already holds an input under
  `nudge-{settled execution}`, the answer is that input and nothing is
  queued or audited again, whatever changed since.
- **Stale.** A lease other than the chain's (`lease_changed`), or an input
  from a person (the owner or a grant) saved since the chain began
  (`person_spoke`), drops the nudge, and the drop is audited. This is
  decided under the lock because the person can queue an input at any
  moment before it.
- **Already shown.** A file whose bytes match any version of any artifact in
  the chat, under any name, is dropped from the names. When none
  is left, the decision is `already_shown`. A file the person already sees,
  unchanged, is not asked about again; once its bytes change, a later chain
  that names it is (this chain's decision stands). An earlier version counts
  too: an agent that went on with `edit_artifact` leaves the file as it was
  published, and publishing that again would undo its later edits.
- Otherwise the input is submitted, and the outcome is written. The nudge
  is for the opening whose lease it just checked: like an app's message, it
  opens and reopens no agent, so an agent that ended or moved in the
  meantime refuses it rather than a fresh opening taking it. `queued` once
  the submission answers with its receipt, `not_queued` when it refuses or
  fails, with the refusal in `because`. The audit records what happened,
  never an intent. A record that cannot be written is said in the gateway's
  log at error level; the durable record of a nudge turn itself is its
  turn-origin record, written by the submission.
- A held input under the nudge's id that is not the nudge's (a refused
  writer cannot make one, but a store written before this rule can) is
  `not_queued`, saying so in `because`.

Each `person_spoke` and `lease_changed` record says in `because` which input
or which two leases decided it. A chain the nudge cannot read (its origin, its
actor, the audit itself), or whose settled id leaves no room for the
`nudge-` prefix, is said in the log and gets no record. A submission that
fails after the agent was asked may still have saved the input; its record
then says `not_queued` while the turn exists, and the turn's own turn-origin
record is the one that holds.

## Restart

A gateway restart drops the nudge's progress in memory, and the observer
does not give a chain that settled before the start again. A nudge that was
given or checked but not yet queued is lost: no nudge is made for that
chain. This is a stated loss, not a repair; the person still has the reply
that names the file. A nudge already queued survives in the session.

## Rules the model checks

The model follows one chain and one candidate path, in four parts chosen
once so each fits the state bound: how the path became a candidate (named,
created, only edited) and whether it is a document; the scope (who started the chain,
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
| `OnlyCandidates` | A nudge names only a file the reply names, or a document or page the chain created. |
| `NotAlreadyShown` | No nudge names a file whose current bytes the chat already shows. |
| `NudgesEveryNamedFile` | A settled chain in scope whose reply names an in-folder file, or whose tools created an in-folder document or page, the chain never published and the chat does not already show, with no person input since and the same lease, is nudged, unless a restart dropped it. |

Each negative control in
[named-file-nudge.mjs](../../../../scripts/state-docs/probes/named-file-nudge.mjs)
removes one check and breaks a rule: a nudge of a nudge turn, of a shared
person's turn, of an agent- or report-started turn and of an internal
input's turn; a nudge after Stop and after a failure; a nudge while a
question waits; the folder test, and the folder test that forgets a chat
with no folder; not reading the chain's publishes; comparing artifact names
instead of resolved paths; the person input and the lease decided only at
the check, not under the submission lock; a fresh id each time instead of
`nudge-{settled execution}`; the invocation hook taken as the settle
instead of the observer; asking about a file whose bytes the chat
already shows; asking about every file the chain wrote, edited ones
included; asking about a created file whatever its kind; and asking only
about named files, which leaves a written document nobody named unshown.

The model leaves out the reply's text (one path stands for up to 4, which go
into the one nudge), what the agent does with the nudge (its own
`publish_file`, with its own rules), the audit rows (including a failed
write and a submission that fails after the decision, written `not_queued`),
and the names the text cannot quote. The eval stories in
[named-file-nudge.md](../../../../design/features/desktop/named-file-nudge.md)
check those against a running gateway. It makes no progress claim.

## Further reading

- [Publish a file to Outputs](attachments/publish-a-file-to-outputs.md): the
  publish the agent makes when nudged.
- [Keep an artifact's versions and their bytes together](artifact-store.md):
  the store the check reads.
