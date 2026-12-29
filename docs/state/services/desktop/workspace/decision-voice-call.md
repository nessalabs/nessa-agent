---
id: desktop-workspace-decision-voice-call
title: Talk decisions through by voice
kind: statechart
status: implemented
sourceRevision: "a1a267f73b38f57ccff0cc5087df06266e1b7f35"
parent: desktop-workspace
summary: One voice session covers the person's whole Decisions queue. Every tool
  names its ask explicitly; easy-to-undo choices settle through the window's
  4-second Undo hold and Cedar decision.settle after read-back; a 30-second call
  lease pauses auto-pick across every waiting ask for that person and restarts
  each wait in full when the call ends or the lease expires.
sources:
  - docs/state/tla/services/desktop/workspace/DecisionVoiceSession.tla
  - crates/nessa-gateway-sessions/src/voice/application.rs
  - crates/nessa-gateway-sessions/src/voice/decision.rs
  - crates/nessa-gateway-sessions/src/voice/calls.rs
  - crates/nessa-gateway-sessions/src/voice/reads.rs
  - crates/nessa-conversation/src/application/service/reviewing/voice_reads.rs
  - crates/nessa-conversation/src/application/service/reviewing/settle.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/workspace/model/decisions-viewer.ts
  - src/desktop/workspace/ui/decisions/decisions-talk.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DecisionVoiceSession.tla
  config: tla/services/desktop/workspace/DecisionVoiceSession.cfg
modelCheck:
  sourceRevision: "a1a267f73b38f57ccff0cc5087df06266e1b7f35"
  checker: tlc-1.7.4
  date: 2026-12-20T02:27:11.925Z
  config: tla/services/desktop/workspace/DecisionVoiceSession.cfg
  modelDigest: 3ebfe07b71b98ab07b0d63248bf2c681eed4fb289939dfb23641d2bcfd01baa0
  states: 304
  held:
    - TypeOK
    - NeverAnswersAGoneAsk
    - SendsOnlyWhatWasSaid
    - VoiceNeverSendsIrreversible
    - UndoActsOnTheNamedAsk
    - NoAutoPickWhileLeaseLive
    - WaitRestartsFromPauseEnd
    - LeaseExpires
  broke: []
  unchecked: []
---
# Talk decisions through by voice

One voice call covers the whole Decisions section. Pressing "Talk through" or
`V` starts one call over the person's waiting queue. The screen follows the
voice as it opens decisions; every tool names its ask explicitly so screen
focus and voice focus never get crossed. When the person chooses an
easy-to-undo choice that picks no folder, the voice reads it back and sends it through the window's
4-second Undo hold into `decision.settle` with actor `voice`. Costly choices,
own words, access asks, and Rethink notes are only filled on screen for the
person to send themselves.

## Who owns what

- **The call grant and the 30-second call lease** belong to the gateway
  (`VoiceCalls`). `voice.startCall({ place: "decisions" })` mints one grant
  over the person's waiting, already-shown (`shown_at_ms` set) asks without
  freezing a list; every tool call re-checks. While the call is open, the
  window renews the lease; when the call ends or the lease expires after
  30 seconds without renewal, the gateway writes `callPauseEndedAtMs` on each
  open ask for that person.
- **Whether an ask still waits, and who may settle it**, belong to the
  conversation service's `decision.settle` path and Cedar (`decisions.cedar`
  policy `decision.voice_only_easy`). Actor `voice` may settle only kind
  `decided`, a named choice whose `undo` is `easy` and that picks no folder, never own words, never an
  access ask, and only with a live grant for that person.
- **The draft, the 4-second Undo hold, and every send** belong to the window's
  Decisions viewer reducer (`decisions-viewer.ts`). Voice tools call into it;
  there is no second send path.
- **The call lifecycle and epoch** belong to `VoiceController`
  (`voice-controller.ts`), exposed to Decisions through `DecisionsCallSource`.
- **Screen focus** belongs to the window. Because the voice's mental model can
  lag the screen, every tool—including `undo` and reads—names its `askId`.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> KeyDialog: Talk through / V, no key saved
    KeyDialog --> Connecting: Save and talk
    Idle --> Connecting: Talk through / V
    Connecting --> Live: queue grant minted, 30s lease started
    Live --> Live: open, read, pick_choice, read-back, decide (4s hold), undo, later, rethink, renew lease
    Live --> Idle: End / V (lease ended, callPauseEndedAtMs stamped)
    Live --> Dropped: connection lost (lease expires after 30s, callPauseEndedAtMs stamped)
    Dropped --> Connecting: Talk through / V
```

## The rules

1. **Never answers a gone ask** (`NeverAnswersAGoneAsk`). Every voice settle
   re-checks under the settle lock that the named ask still waits; an ask
   answered elsewhere mid-call is refused.
2. **Sends only what was said** (`SendsOnlyWhatWasSaid`). Voice `decide(askId)`
   acts on the named ask—never whatever the screen happens to show—and only
   after the choice for that ask was read back.
3. **Voice never sends irreversible choices** (`VoiceNeverSendsIrreversible`).
   The window checks easy-to-undo as a courtesy; Cedar `decision.voice_only_easy`
   enforces that actor `voice` settles only kind `decided`, an easy-to-undo
   choice that picks no folder, never own words, never an access ask, and only with a live grant.
4. **Undo acts on the named ask** (`UndoActsOnTheNamedAsk`). `undo(askId)` only
   cancels a held answer when the hold belongs to `askId`.
5. **No auto-pick while lease is live** (`NoAutoPickWhileLeaseLive`). While the
   person's call lease is live, auto-pick is paused for every waiting ask asked
   of that person.
6. **Auto-pick wait restarts from pause end** (`WaitRestartsFromPauseEnd`).
   When the call ends or the lease expires, `callPauseEndedAtMs` is stamped on
   each open ask and due time reads `max(shownAtMs, callPauseEndedAtMs) + wait`.
7. **Lease expires** (`LeaseExpires`). A call lease that is not renewed expires
   in bounded time so auto-pick is never stranded paused.

The person can end the call by asking for it (`end_call`). An answer still held
for its Undo is waited for, at most ten seconds, before the call ends, so ending
never drops what the person chose. Opening tabs and pages is not offered here.

## Bounded rule model

The model follows one Decisions voice session across two asks (`a1` easy to undo
and eligible for auto-pick; `a2` hard to undo), independent screen focus moves,
answers arriving elsewhere, fill → read-back → decide → 4-second hold → gateway
settle, voice undo, and a bounded clock with lease expiry and auto-pick due
time. Its negative controls live in
[decision-call.mjs](../../../../../scripts/state-docs/probes/decision-call.mjs).
