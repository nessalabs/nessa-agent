---
id: gateway-app-principal-teardown
title: End an installed app's work on revoke or uninstall
kind: statechart
status: implemented
parent: gateway
summary: The owner's revoke fences an app and stops everything it has at work,
  including owed retries and detached commands; uninstall deletes every chat it
  keeps.
sourceRevision: "6ea46a19561d983d851c25789af5f97483a8c439"
sources:
  - crates/nessa-conversation/src/application/service/sharing/principals.rs
  - crates/nessa-conversation/src/application/service/sending/background_tasks.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/ending/delete.rs
  - crates/nessa-conversation/tests/conversation/principals.rs
  - crates/nessa-conversation/tests/conversation/resumption.rs
  - crates/nessa-conversation/tests/conversation/background_tasks.rs
  - crates/nessa-installed-apps/src/application.rs
  - crates/nessa-gateway-work/src/installed_apps/conversations.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AppPrincipalTeardown.tla
  config: tla/services/gateway/AppPrincipalTeardown.cfg
modelCheck:
  sourceRevision: "6ea46a19561d983d851c25789af5f97483a8c439"
  checker: tlc-1.7.4
  date: 2026-12-23T13:05:43.932Z
  config: tla/services/gateway/AppPrincipalTeardown.cfg
  modelDigest: 4376ed071f00a5a540940be35f1b007724592d5f71e8aa48cffdad4b95fe5f3d
  states: 327
  held:
    - TypeOK
    - RevokeLeavesNothingRunning
    - UninstallLeavesNothing
    - NoIssueWorkAfterFence
  broke: []
  unchecked: []
---
# End an installed app's work on revoke or uninstall

Revoking an installed app ends its credential, then fences it, then stops
what it has at work. Uninstalling does the same, but deletes every chat it
keeps instead of stopping them, and only then removes its package. Both go
through the app's gate in the conversation service, described on
[the gate's page](app-principal-gate.md).

```mermaid
stateDiagram-v2
    [*] --> Live
    Live --> Revoked: revoke or uninstall / credential revoked
    Revoked --> Fenced: fence_principal / gate taken, so every admitted call has landed
    Fenced --> Ending: stop_principal or delete_principal / what to end read under the gate
    Ending --> Done: each agent closed and its commands stopped, or each tombstone written
    Ending --> Fenced: a chat could not be stopped or deleted / owner asks again
    Done --> Live: credential issued anew / unfence
```

## Why each step is there

- **The fence.** A call can pass its credential check a moment before the
  revoke and still be on its way. Taking the gate waits for it to land, so
  the stop or delete that follows finds it. After the fence nothing more of
  the app is admitted, not even a message to a chat already at work, which
  the credential would not have been asked about.
- **What a stop ends.** Every chat the gate finds with work, its own or
  one made for it in its project: a turn running
  or queued, a turn owed a retry, a detached background command, or an ask
  auto-pick will answer. A chat
  owed a retry has no agent open, so it is opened first, and closing it
  declines what it owed. Its unfinished mark goes with it, so no retry
  resumes it later. Each detached command of the chat is stopped and its
  result withdrawn, and its record is kept with the stop's cause. An ask
  auto-pick would answer is paused and left for a person. These steps are
  independent: closing the agent and stopping its commands run side by side,
  and every step is tried for every chat even when one fails, so a close
  held up to its stop budget never keeps a command running. The first
  failure is then answered.
- **A command started during the stop.** Until its agent is closed, a turn
  can still start a command. So once the close has finished, the chat's
  commands get a last pass. A start still on its way when a pass runs is
  refused when it would save, because each pass moves that chat's stop
  epoch, and every start checks the epoch it began with under the same
  write lock. A start on its way counts as work of its chat until it is
  saved or refused, even when its turn ends first.
- **What a delete ends.** Every record of the app's without a tombstone,
  read under the gate, whether the catalogue lists it or not. A chat in
  the app's project is the person's, so the delete leaves it; uninstall
  removes it with [the project](app-project-chats.md). A delete
  counts as done once the chat's tombstone is written. Writing it closes the
  agent, drops what it owed and stops its commands. From then on every
  command on it is refused, and the service finishes erasing it on its own.

A stop closes each chat's agent under its submission lock, so a message on
its way finishes landing first and settles on the stopped agent, and what
was queued goes with it.

If a stop or delete fails partway, the owner's request is answered
`app_conversations_unavailable` and nothing is recorded yet. An uninstall
leaves the app installed, and the fence stays up. A retry asks again: a stop
finds only what is still at work, a delete finds only what is still kept.
Nothing remembers what an earlier attempt did, so nothing can be counted
twice or lost.

The owner's plain Stop on the apps page stops the same way but fences
nothing: the app may start work again within its limits.

## Bounded rule model

The model follows one app with two chat ids and one call slot, reused once
its call ends, at most two kept and one at work. It has the app's calls,
turns that settle, back off to a retry and resume outside the gate, detached
work that outlives its turn (commands and asks auto-pick will answer), a
command start in two steps (checked against its turn, then saved), and the
owner's revoke, fence, and end steps, each interleaving with the rest. The
end is two steps too: the read and first pass over commands, then the close
with the last pass. The catalogue is left out, as if it
listed nothing yet. It
checks that a finished revoke leaves nothing running or owed, that a
finished uninstall leaves nothing kept or running, and that nothing an
app's issue call writes (`while_unfenced`: issue create, list and read under
the same gate) lands once the app is fenced. An issue's lead is the app's
own create, admitted before the issue call takes the gate. What an issue call writes is
the person's, in the app's project, so the end leaves it.

It abstracts Cedar to the two limits and the credential, a stop to closing
the agent and stopping its commands, and a delete to its tombstone. The read
of what to end and the first pass are one step, since nothing new is
admitted once fenced. A partial failure and its retry, the plain owner Stop, a credential
issued anew, restart (see [the gate's page](app-principal-gate.md)),
channels, steer injection and a second app are excluded. The rules hold
here without the fence flag: what they need is the fence's wait for the
gate. The flag is what keeps a credential issued anew from reopening a
fenced app early, which is excluded. It checks safety on a
finite state space only, not the Rust code and not eventual completion. The
negative controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs).
