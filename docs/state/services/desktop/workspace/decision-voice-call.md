---
id: desktop-workspace-decision-voice-call
title: Talk a decision through by voice
kind: statechart
status: implemented
sourceRevision: "fc38fb20fe095a99a26c12e65b37cdb32aae55fd"
parent: desktop-workspace
summary: A voice call about one waiting decision reads only that decision's chat
  while the decision waits, can fill in the person's answer but never send it,
  drops read answers meant for an earlier call, and is told once when the
  decision is answered somewhere else.
sources:
  - docs/state/tla/services/desktop/workspace/DecisionCall.tla
  - crates/nessa-gateway/src/voice/application.rs
  - crates/nessa-gateway/src/voice/decision.rs
  - crates/nessa-conversation/src/application/service/voice_reads.rs
  - src/desktop/voice/application/voice-controller.ts
  - src/desktop/voice/ui/decision-call.tsx
  - src/desktop/workspace/model/decisions-viewer.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/DecisionCall.tla
  config: tla/services/desktop/workspace/DecisionCall.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-11T19:54:44.126Z
  config: tla/services/desktop/workspace/DecisionCall.cfg
  modelDigest: 31769c7afe72aaf9cf0520428ae90d65287e68c82ca206e668bb9f4bb9ccc2bd
  states: 262
  held:
    - TypeOK
    - OnlyPersonSends
    - ReadsStayInBoundChat
    - NoStaleDelivery
    - VoiceNeverTouchesALockedDraft
    - ToldAtMostOnce
    - AnswerSentOnce
    - OpenCallHoldsAutoPick
    - SettledIsTold
  broke: []
  unchecked: []
---
# Talk a decision through by voice

Each waiting decision has a call icon, in the Decisions view's top bar and on
the chat's decision card. Pressing it starts a voice call about that one
decision; pressing it again ends it. The person asks why, what else, what it
costs; the voice reads the chat and its folder to answer, and can put a choice
into the answer when the person clearly chose. Only the person's Decide sends.

## Who owns what

- **Whether the ask still waits, and its auto-pick**, are the gateway's
  decision record. The call is minted from that record (`voice.startCall`
  with `askId`): the window names only the chat and the ask.
- **What the voice may read** is the gateway's call grant: the grant id the
  mint returned, for the person it was minted for, the chat it names, while
  that ask waits. Each read (`voice.read`) is checked against it, and against
  Cedar's `conversation.read` for that chat, as the chat's own reads are.
- **The call and its epoch** are the window's `VoiceController`. Each start
  is a new epoch; a read answer is handed to the call only if it is still the
  call that asked.
- **The draft, the lock and every send** are the Decisions viewer reducer's.
  `pick_choice` is one more reducer event, refused while the answer is
  locked or going.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> KeyDialog: icon, no key saved
    KeyDialog --> Connecting: Save and talk
    Idle --> Connecting: icon
    Connecting --> Open: connected
    Open --> Open: read, pick a choice
    Open --> Settled: the decision left the list
    Settled --> Idle: told once, call ends
    Connecting --> Idle: icon again
    Open --> Idle: icon again
    Open --> Dropped: the call dropped
    Dropped --> Connecting: icon
```

## The rules

1. **Only the person sends** (`OnlyPersonSends`). The voice has no tool that
   sends; `pick_choice` fills the draft and the voice asks the person to
   press Decide.
2. **Reads stay in the call's chat** (`ReadsStayInBoundChat`). A read names a
   grant; the gateway answers it only for that grant's chat, its person and
   while its ask waits. File reads stay inside the chat's folder, refuse
   links out of it, binary files and secret files, and are bounded.
3. **No read answer reaches a later call** (`NoStaleDelivery`). The window
   hands an answer on only to the call of the epoch that asked.
4. **The voice never changes a locked or going answer**
   (`VoiceNeverTouchesALockedDraft`).
5. **The call is told at most once that the decision settled**
   (`ToldAtMostOnce`), and an open call whose decision settled is told or
   ends (`SettledIsTold`). The window then ends the call.
6. **An ask answered elsewhere never gets a second answer from here**
   (`AnswerSentOnce`).

7. **An open call's ask never auto-picks** (`OpenCallHoldsAutoPick`): the
   gateway pauses auto-pick when it sets up the call, under the lock
   auto-pick answers under, before the call is handed out. If auto-pick won
   first, the ask no longer waits and the call is refused. The window never
   pauses or resumes auto-pick itself, and the pause stays after the call,
   also when the provider then refuses to start it. The gateway pauses
   first and only then checks that the ask still waits, so the check
   cannot go stale. Once the call is on, the window reads the decisions
   again so the card says auto-pick is paused.

## Bounded rule model

The model follows one call about one ask in chat `c1`, with a second chat `c2`
the voice may try to read, and two calls in a row so a read answer from the
first can arrive during the second. At most one read is in flight. Auto-pick,
an answer from elsewhere and the person's own pick and Decide race the call.
Its negative controls (in `scripts/state-docs/probes/decision-call.mjs`) let
the gateway answer for any chat, let the window skip the epoch check, let the
voice fill a locked draft, let the voice send, tell the call twice, and open
the call without the pause.

Two answers racing (phone and window at once) are not modelled here: the
Needs you viewer's model owns that, and this call adds no send path.
