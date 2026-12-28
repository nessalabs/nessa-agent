# Feature: Talk decisions through by voice

## User intent

One voice session covers the whole Decisions section. Pressing "Talk through"
at the top of the queue, or `V` anywhere in Decisions, starts one call over
every waiting decision asked of the person. The voice says how many decisions
wait and opens the first; the screen follows the voice as it moves through the
queue. When the person chooses an easy-to-undo option, the voice reads it back
and sends it through the window's 4-second Undo hold; saying "undo" cancels it
within the hold. Costly choices, irreversible choices, own words, access asks,
and Rethink notes are only filled on screen for the person to send themselves.
No captions float over the page: the call pill's transcript toggle opens the
transcript as a column beside the page (or a bottom sheet on narrow windows).
With no OpenAI key saved, starting the call opens the existing key dialog first.

Sources:

- Decisions v2 plan (rev 7) and handoff (`claude.ai/artifact/TqktxkooNTcUXQxeRcwRUn`).
- [Talk decisions through by voice](../../../docs/state/services/desktop/workspace/decision-voice-call.md):
  the statechart and its TLA+ model `DecisionVoiceSession`.
- [Decisions v2 screens](decision-screens-v2.md): the screens and `DecisionsCallSource` port.
- [Voice chat](../../../docs/design/voice-chat.md): the call this one is a kind of (rows K1-K9, V1-V18).

## Observations and assumptions

- The gateway owns the call grant, the 30-second call lease, whether each ask
  still waits, and Cedar `decision.settle` (`decision.voice_only_easy`).
- The window's Decisions viewer reducer (`decisions-viewer.ts`) owns drafts,
  the 4-second Undo hold, and every send; voice tools call into it rather than
  adding a second send path.
- `VoiceController` (`voice-controller.ts`) is the one owner of a live call in
  the window, adapted behind `DecisionsCallSource`.
- Screen focus belongs to the window and may move independently of the voice,
  so every tool—including `undo` and reads—names its `askId`.

## Requirements

- **DVOICE-001**: A Decisions voice session is minted from `{ place: "decisions" }` as one call grant over the person's waiting, already-shown (`shown_at_ms` set) asks without freezing the queue at mint; every tool call re-checks the grant and whether the named ask still waits (`decision_not_waiting`).
  Required scenarios: queue-brief-in-stakes-order, settled-ask-refused
- **DVOICE-002**: Every read tool (`read_session`, `list_changes`, `read_change`, `list_files`, `read_file`, `search_files`) names its `askId` and reads only through the live Decisions grant for that person while that ask waits, inside the asking chat's folder, never a secret file or binary, with bounded answers.
  Required scenarios: reads-stay-in-the-chat, reads-end-with-the-ask, file-rules
- **DVOICE-003**: Every action tool names its `askId` (`open_decision`, `pick_choice`, `decide`, `undo`, `later`, `rethink`). `decide(askId)` sends only an easy-to-undo named choice after read-back, through the window's 4-second Undo hold and `decision.settle` with actor `voice` and the live grant in Cedar context (`decision.voice_only_easy`: kind `decided`, choice `undo == easy` that picks no folder, never own words, never an access ask, live grant for this person). Costly choices, own words, and `rethink` only fill the draft; `undo(askId)` cancels only a hold matching `askId` and tells the voice when already sent.
  Required scenarios: voice-sends-easy-after-readback, costly-choice-only-filled, undo-in-and-after-hold, cedar-voice-only-easy
- **DVOICE-004**: A read answer for an earlier call never reaches a later one.
  Required scenarios: stale-read-dropped
- **DVOICE-005**: The screen follows `open_decision(askId)`; when the screen moves or the queue changes mid-call, the window tells the call (`Now showing: ...`, `New decision: ...`, `Answered elsewhere: ...`) and never settles an ask answered elsewhere.
  Required scenarios: screen-follows-voice, answered-elsewhere-mid-call
- **DVOICE-006**: Starting a Decisions call acquires a 30-second call lease that pauses auto-pick for every waiting ask asked of this person; the window renews the lease while open. One failed renewal does not end the call: the window asks again every 2 seconds, and ends the call only when the gateway says it no longer knows it (`voice_grant_unknown`) or 30 seconds have passed since the last renewal that succeeded. When the call ends or the lease expires without renewal, the gateway writes `callPauseEndedAtMs` on each open ask and restarts its auto-pick wait in full (`max(shownAtMs, callPauseEndedAtMs) + wait`). No captions float over the page; the transcript opens only behind the call pill's toggle.
  Required scenarios: lease-pauses-and-restarts-auto-pick, talk-through-and-transcript

## Plan

- [x] Model `docs/state/tla/services/desktop/workspace/DecisionVoiceSession.tla`
  with its controls in `scripts/state-docs/probes/decision-call.mjs`.
- [ ] Protocol changes (`voice.startCall({ place: "decisions" })`, `voice.callTool`
  with `askId`, `voice.renewCall`, `voice.endCall`, `voiceGrantId` on message
  sends, `VoiceToolName` additions) and Cedar `decision.voice_only_easy`.
- [ ] Gateway Decisions brief, queue grant, 30-second call lease + expiry
  sweeper, `callPauseEndedAtMs` in `owner_decisions` and `auto_pick_deadline`.
- [ ] Desktop `DecisionsCallSource` adapter built on `VoiceController`, wired
  in `dependencies.ts` / `main.tsx`, deleting per-ask `voice/ui/decision-call.tsx`.
- [ ] Gateway unit tests for grant, lease, and Cedar actor × undo × access
  matrix; controller and adapter tests; desktop eval story
  `verification/eval/desktop/stories/decision-voice-call.ts`.

## Verification

- TLC on `DecisionVoiceSession.cfg`, controls in `scripts/state-docs/probes/decision-call.mjs`.
- `cargo test -p nessa-gateway-sessions voice`, `cargo test -p nessa-gateway voice`, `cargo test -p nessa-conversation`.
- `pnpm vitest run src/desktop/voice src/desktop/workspace/ui/decisions src/desktop/workspace/model/decisions-call`.
- `pnpm eval:web && pnpm eval --only decision-voice-call.ts`.
