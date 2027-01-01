# Asking the agent to show the files it named

## User intent

When an agent's turn ends by naming a file it wrote in the chat's folder,
such as "I wrote the report to `report.md`", and does not show it, Nessa asks
the agent once to show that file with `publish_file`. The person sees one quiet
line, "Asked to show report.md", and then the file's card. Nessa never
publishes for the agent, never asks when the person has already written again,
and never asks about a file whose current bytes the chat already shows.
The same ask covers a document or page the turn's own file tools created and
the reply never named, so a written doc reaches the chat as a card whether or
not the agent mentions it.

Sources, each quoted where a rule below rests on it:

- Tracking issue `#2181`, Saurav: "the agent should always show things like an
  artifact instead of mentioning it by name or path it wrote things to".
  Every rule below rests on it.
- Saurav, 2026-12-13: "The agent always doesnt put documents as artifacts can
  we have a proper systematic way in which artifacts will be produced".
  NUDGE-005 rests on it.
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
- "Already shown" means the file's current bytes match any version of an
  artifact in this chat, under any name, or the chain itself published that
  path. An earlier version counts because an agent goes on from what it
  published with `edit_artifact`, which leaves the file as it was: asking for
  that file again would put the old text over the newer document
  ([the outline](document-outline.md)).
- "Created" is read from the chat's own saved record, never from clocks or
  file times: a completed edit-kind tool call of the chain reports a diff with
  no old text for the path, and no earlier tool call in the conversation (an
  earlier turn, or earlier in this chain) touched a path that `FolderFiles`
  resolves to the same file. A call touched every path any of its updates
  reported, as a location or a diff, not only those left after its updates
  were merged. Sameness is decided by `FolderFiles` alone: every earlier path
  is resolved, and when there are more than 1024 of them none of the chain's
  writes counts as created. An earlier path that no longer resolves (its file
  or link is gone) is not an earlier touch. That is what the rule checks, not whether the
  file was new on disk.
- Assumption, held for Claude only: Claude reports a `Write` that overwrites a
  file with no old text too, but it must read a file before it overwrites it,
  so the read is the earlier touch that keeps an overwritten README out.
- Known gaps, accepted: an agent that overwrites a file it never read in this
  chat with a write it reports as having no old text (a Codex `apply_patch`
  Add over an existing file) makes that file look created; a file the person
  gave by mention or attachment, or one read before the record kept, is not an
  earlier touch. Both lead at most to one extra ask, which the agent can
  answer by publishing or saying no. An agent that does not report its writes
  as diffs, or a file written by a shell command, is covered only by NUDGE-001. Created
  files come before named ones in the nudge's four names. Whether the file is a
  document or a page is read from its extension by `media_type_for`, the one
  owner of a published file's type (PUBLISH-003), so the nudge asks about
  exactly the files that would open as a document or page once published.
  Both the path as written and the file it resolves to must have such an
  extension, so a link and its target never disagree about the kind.
- The decision record keeps, beside each name it asked about, whether the
  reply named it or the chain created it.

## Requirements

- **NUDGE-001**: A completed turn the person started that names a file in the chat's folder without showing it gets exactly one nudge turn, written as Nessa's (`nudge-{execution}`, cause `named_file`), and the window shows "Asked to show report.md" and the file's card, never the ask's own text.
  Required scenarios: named-file-shown-after-nudge
- **NUDGE-002**: A file the chain published, under any name, or whose current bytes are any version of an artifact in the chat, gets no nudge, and the audit records `already_shown`; once its bytes change, naming it gets a nudge.
  Required scenarios: already-shown-file-not-asked, edited-since-not-asked
- **NUDGE-003**: When the person (the owner or someone the chat is shared with) writes again after the turn began, no nudge is sent and the audit records `person_spoke`; a continuation, auto-pick or event is not the person writing.
  Required scenarios: person-spoke-first
- **NUDGE-004**: A turn that failed gets no nudge decision at all; the next completed turn is judged on its own.
  Required scenarios: failed-turn-not-asked
- **NUDGE-005**: A completed turn the person started whose own file tools reported a write with no old text to a markdown or HTML file in the chat's folder that no earlier tool call in the chat touched, and that did not show it, gets the same one nudge, even when the reply never names it, and the nudge names it by its path inside the folder; a file the turn only edited or overwrote, or created with another extension, is asked about only when named.
  Required scenarios: created-document-shown-after-nudge

## Plan

- [x] `model` `docs/state/tla/services/gateway/NamedFileNudge.tla` with its
  negative controls in `scripts/state-docs/probes/named-file-nudge.mjs`
  (NotAlreadyShown, NoNudgeAfterPersonInput, OneNudgePerChain and the rest).
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-shows-the-file.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-already-shown.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-edited-since.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-person-first.ts`.
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-failed-turn.ts`.
- [x] `model` `NamedFileNudge.tla` mode `source` with OnlyCandidates and the
  controls "every file the chain wrote", "a created file whatever its kind"
  and "only named files" (NUDGE-005).
- [x] `eval` Story `verification/eval/desktop/stories/named-file-nudge-created-document.ts`.
- [x] `unit` `crates/nessa-conversation/tests/conversation/named_file_nudge_paths.rs`
  (which words of a reply are paths, which created files are candidates, and
  the nudge text the desktop reads).
- [x] `unit` `crates/nessa-session-view/src/nudge.rs` (ids and text).
- [x] `unit` `src/conversation/model/named-file-nudge.test.ts` (the line
  the window shows, from the shared fixture).

## Verification

- `docs/state/tla/services/gateway/NamedFileNudge.tla`
- `verification/eval/desktop/stories/named-file-nudge-shows-the-file.ts`
- `verification/eval/desktop/stories/named-file-nudge-already-shown.ts`
- `verification/eval/desktop/stories/named-file-nudge-edited-since.ts`
- `verification/eval/desktop/stories/named-file-nudge-person-first.ts`
- `verification/eval/desktop/stories/named-file-nudge-failed-turn.ts`
- `verification/eval/desktop/stories/named-file-nudge-created-document.ts`
- `crates/nessa-conversation/tests/conversation/named_file_nudge_paths.rs`
- `src/conversation/model/named-file-nudge.test.ts`
