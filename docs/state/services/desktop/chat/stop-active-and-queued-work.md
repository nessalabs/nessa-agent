---
id: "desktop-chat-stop-active-and-queued-work"
title: "stop active and queued work"
kind: "flow"
status: "mixed"
summary: "Stop targets the captured turn: withdraw it from the queue or cancel it if active."
sourceRevision: "69b32e4d4d29ce79e3d5a7490ac0ec26e5397046"
parent: "desktop-chat"
sources:
  - "src/panel/ui/app.tsx"
  - "src/conversation/adapters/store/slice.ts"
  - "crates/nessa-conversation/src/application/service.rs"
  - "crates/nessa-conversation/src/application/service/ending/close.rs"
  - "crates/nessa-agent-engine/src/agent_execution/agents/lifecycle.rs"
  - "crates/nessa-conversation/src/application/service/sending/mutation.rs"
  - "crates/nessa-conversation/src/application/service/ending/parent_stop.rs"
  - "crates/nessa-conversation/src/application/service/sending/thread_report_admission.rs"
  - "crates/nessa-conversation/src/application/service/sending/thread_reports.rs"
  - "crates/nessa-server/src/composition/runtime_config.rs"
  - "crates/nessa-conversation/tests/conversation/parent_stop/confirmed_recovery.rs"
  - "verification/eval/turns/stories/thread-stop-reaches-child-and-grandchild.ts"
  - "crates/nessa-conversation/tests/conversation/mutation_commands.rs"
  - "src/conversation/application/usecases/control-failure.ts"
  - "src/conversation/adapters/store/control-failure.test.ts"
  - "crates/nessa-conversation/tests/conversation/application.rs"
  - "crates/nessa-conversation/tests/conversation/close_release.rs"
  - "crates/nessa-conversation/tests/conversation/attachments.rs"
diagramLinks: {}
---

# stop active and queued work

Stop targets the captured turn: withdraw it from the queue or cancel it if active. Unrelated queued turns and the agent attachment remain available.

The panel captures the running turn, or its latest unsettled submission, together with its conversation identity. A delayed Stop cannot target a different conversation after tab rebinding. Stop can overtake a pending send; the prepared operation remembers it and asks again after admission. Closing the attachment, deleting a conversation and detaching a tab are separate operations. Stop does not release uploaded images or prove external tool effects were reversed.

```mermaid
stateDiagram-v2
    [*] --> Captured: Capture conversation and turn
    Captured --> Requesting: Stop / retain prepared stop intent
    Requesting --> Withdrawn: Named turn still queued / remove only that turn
    Requesting --> CancelRequested: Named active turn / provider accepts cancellation
    Requesting --> AlreadyFinal: Named turn has ended / send no cancel
    Requesting --> Refused: Missing target, unsupported cancel or typed refusal
    Requesting --> Unknown: Reply lost or original attempt interrupted
    Unknown --> Reconciling: Panel follows current view / preserve uncertainty
    Withdrawn --> Refreshed: Follow authoritative view
    CancelRequested --> Refreshed: Follow actual turn settlement
    AlreadyFinal --> Refreshed: Follow authoritative view
    Refused --> Refreshed: Show failure and refresh
    Reconciling --> Refreshed: Preserve known or uncertain outcome
    note right of CancelRequested
        Cancellation acknowledgement is not process cleanup.
        Unrelated queued turns and image holds are not closed.
    end note
```

The [mutation command regressions](../../../../../crates/nessa-conversation/tests/conversation/mutation_commands.rs) cover queue-to-active races, a concurrent close, unsupported cancellation, finished turns and receipt recovery. They distinguish the durable Stop command from the eventual turn outcome. The panel refreshes the current view after failure; it does not automatically look up or replay a Stop receipt. Explicit command clients can read the original receipt with its exact binding.

## Owned descendants

Stopping an active parent also captures unfinished owned child and grandchild
turns by default. The gateway selects exact execution identities through the
existing ownership coordinator. It withdraws captured report-created parent
inputs before cancelling the parent, then stops the selected descendants.
Unrelated conversations are outside that selection. The namespace setting
`subagents.stopChildrenOnParentStop: false` selects parent-only scope; it does
not close the descendant lifetimes or change their permissions.

Reports retain their typed child-conversation and watched-execution origin while
the mutation receipt keeps its original caller. Legacy Person-shaped report
history remains readable, but a canonical person-command receipt anywhere in
its continuation chain excludes that work from report capture and acknowledgement.
Only later genuine person admission releases a stopped report; an agent's input
does not carry that authority. Cedar's restriction on agent-initiated relay tools
remains in force.

The [parent Stop browser check](../../../../../verification/eval/turns/stories/thread-stop-reaches-child-and-grandchild.ts)
drives the window Stop button across owned child and grandchild threads. The
[recovery regressions](../../../../../crates/nessa-conversation/tests/conversation/parent_stop/confirmed_recovery.rs)
retain the original confirmed Stop actor after process loss and distinguish
unconfirmed receipts. These are separate from the unresolved historical default
stress run in which parent and descendants stayed active; a later passing
reproduction does not establish that failure's cause.

This page's source checkpoint covers the panel's captured target, the gateway's
selection/order, the configuration default and the cited regression contracts at
that revision. It is not a fresh admission-lock review, a process-cleanup proof,
or executed browser/platform evidence for the integrated tree. Other state
pages retain their own checkpoints. The recovery integration review checked the
captured target, selected receipt order and recovered root actor again at this
checkpoint, including main's typed agent provenance alongside the existing
report admission guard. The fixture starts its nested delegation from a genuine
person turn, correlates seed/grandchild/report origins exactly, and observes
the override's captured executions through the full observation window. The
five-second admission regression now isolates writer acquisition from receipt
completion; fresh Windows qualification is still required. Browser downloads were
blocked by the environment policy. The [recovery evidence](../../../../../verification/desktop/evidence/parent-stop/recovery/README.md)
separately records current system-Chromium results and earlier failures. This
source checkpoint does not establish WebKit, Swift phone or hosted worker
qualification.

## Further reading

[Source](../../../../../src/panel/ui/app.tsx) · [Related source](../../../../../src/conversation/adapters/store/slice.ts) · [Related tests](../../../../../src/conversation/adapters/store/control-failure.test.ts)

## Model coverage

Disposition: shared owner model. SDK scheduling and cleanup own stopped work and retained resource cleanup. [sdk-cleanup](../../sdk/cleanup.md) [sdk-scheduling](../../sdk/scheduling.md)

Excluded: The desktop stop-control pending state and gateway/UI error projection are not modeled here.

Source review scope: owner entry points and relevant regression declarations were inventoried against frozen source `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. Existing source checkpoints are retained where this was a partial review. A model result establishes bounded design safety only. Browser appearance and interaction were not checked.

The gateway [Parent Stop owner](../../gateway/parent-stop.md) models the captured descendant target set and durable receipt recovery. It does not imply that closing a local tab stops those targets, or that a stop acknowledgement proves physical release.
