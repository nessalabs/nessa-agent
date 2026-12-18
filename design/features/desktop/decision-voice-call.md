# Feature: Talk a decision through by voice

## User intent

Each waiting decision has a call icon in its decision pill, at the bottom of
the decision page ([decision pill](decision-pill.md)). Pressing it starts a voice call that already knows
the decision, the chat it came from and the files that chat touched; pressing
it again ends the call. The person asks questions and thinks out loud; the
voice reads what it needs and can put a choice into the answer. Only the
person's own Decide sends anything to the agent. With no OpenAI key saved,
the icon opens the existing key dialog first.

Sources:

- Plan, approved with mock v2 on 2026-12-11: claude.ai/artifact/2X3Rz9oRt1kuxgighWzpK4.
- [Decision voice call](../../../docs/state/services/desktop/workspace/decision-voice-call.md):
  the statechart and its TLA+ model `DecisionCall`.
- [Voice chat](../../../docs/design/voice-chat.md): the call this one is a
  kind of (rows K1-K9, V1-V18).

## Observations and assumptions

- The gateway owns whether an ask still waits, and the draft, the lock and
  every send belong to the Decisions viewer reducer (`decisions-viewer.ts`).
- The realtime provider is OpenAI in the product and the scripted provider in
  checks; both take the instructions and tools fixed when the call is minted.
- Who may read a chat is Cedar's `conversation.read`, asked as the chat's own
  reads ask it; a call adds no new authority, only a narrower one.

## Requirements

- **DVOICE-001**: A decision call is minted from the gateway's own record of the ask: the window names only the chat and the ask, and an ask that no longer waits is refused (`decision_not_waiting`).
  Required scenarios: brief-from-the-ask-record, settled-ask-refused
- **DVOICE-002**: The voice reads only through the call's grant: the chat it was minted for, while its ask waits, for the person it was minted for, inside the chat's folder, never a secret file or a binary, and each answer is bounded.
  Required scenarios: reads-stay-in-the-chat, reads-end-with-the-ask, file-rules
- **DVOICE-003**: The voice never sends: `pick_choice` only fills the viewer's draft, never a locked or sending answer, and the answer goes only on the person's Decide.
  Required scenarios: pick-fills-the-draft, pick-refused-when-locked
- **DVOICE-004**: A read answer for an earlier call never reaches a later one.
  Required scenarios: stale-read-dropped
- **DVOICE-005**: A call whose ask is answered elsewhere is told once, then ends; the icon goes back to rest.
  Required scenarios: answered-elsewhere-mid-call
- **DVOICE-006**: The icon starts and ends the call, opens the key dialog when no key is saved, and shows connecting, on and dropped; when the gateway sets up the call, it pauses auto-pick for its ask before handing the call out (and before checking the ask still waits), and the pause stays after, also when the call then fails to start.
  Required scenarios: icon-toggle-and-key, auto-pick-paused

## Plan

- [x] Model `docs/state/tla/services/desktop/workspace/DecisionCall.tla` with
  its controls; DVOICE-001..006 map to its invariants.
- [x] Gateway unit tests for the brief, the grant and the folder rules
  (`crates/nessa-gateway/src/voice/`, `crates/nessa-conversation`).
- [x] Controller tests for the decision call kind
  (`src/desktop/voice/application/voice-controller.test.ts`).
- [x] Desktop story `verification/eval/desktop/stories/decision-voice-call.ts`
  (`icon-toggle-and-key`): the icon starts a call naming the ask, the scripted
  voice reads a file through the grant, `send_to_agent` is refused, a pick
  fills the draft and shows "Picked on the call" in Decisions, the ask is
  answered elsewhere, the voice is told once and the call ends.

## Verification

- TLC on `DecisionCall.cfg`, controls in `scripts/state-docs/probes`.
- `cargo test -p nessa-gateway voice`, `cargo test -p nessa-conversation voice`.
- `pnpm vitest run src/desktop/voice`.
- `pnpm eval --only decision-voice-call.ts`.
