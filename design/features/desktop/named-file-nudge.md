# Asking the agent to show the files it named

## User intent

When an agent's turn ends by naming a file it wrote in the chat's folder,
such as "I wrote the report to `report.md`", and does not show it, Nessa asks
the agent once to show that file with `publish_file`. The person sees one quiet
line, "Asked to show report.md", and then the file's card. Nessa never
publishes for the agent, never asks when the person has already written again,
and never asks about a file whose current bytes the chat already shows.

Sources, each quoted where a rule below rests on it:

- Tracking issue `#2181`, Saurav: "the agent should always show things like an
  artifact instead of mentioning it by name or path it wrote things to".
  Every rule below rests on it.
- [Named-file nudge](../../../docs/state/services/gateway/named-file-nudge.md):
  the statechart page, with the model `NamedFileNudge.tla` and its negative
  controls.
- [Publishing files](publish-file.md): `publish_file` and PUBLISH-002, the
  instruction every agent is given at launch. This feature is the check after
  the turn for an agent that did not follow it.

## Observations and assumptions

- The gateway is a local world with a mock Codex agent. The stories bind the
  named-file audit, so a story passes because of the nudge decision it reads,
  never because the nudge was switched off.
- A turn's chain is the turn and every turn resumed from it. The nudge looks
  at the chain once it settles, from the saved invocation records, never from
  the agent's hook alone.
- Only a chain the person started is asked about, only when it completed and
  no question waits, and only while the same lease is live and nothing from
  the person arrived after the chain began. These are checked under the
  submission lock, so a person's message and the nudge cannot both win.
- "Already shown" means the file's current bytes match the newest version of
  an artifact in this chat, under any name, or the chain itself published that
  path.

## Requirements

- **NUDGE-001**: A completed turn the person started that names a file in the chat's folder without showing it gets exactly one nudge turn, written as Nessa's (`nudge-{execution}`, cause `named_file`), and the window shows "Asked to show report.md" and the file's card, never the ask's own text.
  Required scenarios: named-file-shown-after-nudge
- **NUDGE-002**: A file the chain published, under any name, or whose current bytes are the newest version of an artifact in the chat, gets no nudge, and the audit records `already_shown`; once its bytes change, naming it gets a nudge.
  Required scenarios: already-shown-file-not-asked
- **NUDGE-003**: When the person (the owner or someone the chat is shared with) writes again after the turn began, no nudge is sent and the audit records `person_spoke`; a continuation, auto-pick or event is not the person writing.
  Required scenarios: person-spoke-first
- **NUDGE-004**: A turn that failed gets no nudge decision at all; the next completed turn is judged on its own.
  Required scenarios: failed-turn-not-asked

## Plan

- [x] `model` `docs/state/tla/services/gateway/NamedFileNudge.tla` with its
  negative controls in `scripts/state-docs/probes/named-file-nudge.mjs`
  (NotAlreadyShown, NoNudgeAfterPersonInput, OneNudgePerChain and the rest).
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-shows-the-file.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-already-shown.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-person-first.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-failed-turn.ts`.
- [x] `unit` `crates/nessa-conversation/tests/conversation/named_file_nudge_paths.rs`
  (which words of a reply are paths, and the nudge text the desktop reads).
- [x] `unit` `crates/nessa-protocol/src/conversation/nudge.rs` (ids and text).
- [x] `unit` `src/desktop/workspace/model/named-file-nudge.test.ts` (the line
  the window shows, from the shared fixture).

## Verification

- `docs/state/tla/services/gateway/NamedFileNudge.tla`
- `verification/eval/desktop/stories/named-file-nudge-shows-the-file.ts`
- `verification/eval/desktop/stories/named-file-nudge-already-shown.ts`
- `verification/eval/desktop/stories/named-file-nudge-person-first.ts`
- `verification/eval/desktop/stories/named-file-nudge-failed-turn.ts`
- `crates/nessa-conversation/tests/conversation/named_file_nudge_paths.rs`
- `src/desktop/workspace/model/named-file-nudge.test.ts`
