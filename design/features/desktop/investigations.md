# Show an investigation as it happens, and prove its answer

## User intent

Saurav, 2026-12-31: an artifact for investigations, where "I know exactly what
it's doing right now", with an "evidence chain" that goes down to the "actual
logs", "progressively disclosed". Later the same day, after the page was tried
on five real failed checks: "Let's build it now".

Sources:

- [#3442](https://github.com/nessalabs/nessa-agent/issues/3442) has the scope and
  what waits.
- [Artifact library](../gateway/artifact-library.md) LIBRARY-004 owns the
  `investigation` kind.
- [Agent thread tools](../../../docs/design/agent-thread-tools.md) lists the tool.

## What it is made of

An investigation is one JSON file, format `nessa.investigation/1`, kept as an
artifact with versions like any other. Its parts:

| Part | What it is |
| --- | --- |
| Question | What the agent was asked to find out |
| State | `looking`, `found`, `likely`, `several` or `not_found` |
| Claim | One sentence, what caused it (other claims), and its evidence |
| Evidence | `quote` (words copied from somewhere), `absent` (words that are not in a file) or `said` (the agent's own count or working) |
| Next | One step, and what it touches |

The agent hands in the parts with the tool `show_investigation`. Nessa looks up
every quote that names a file in the chat's folder, and keeps the line it found
with the lines around it. The page never says more than the record holds.

## Scope

In: the kind, the tool, the page beside the chat, live updates, "Ask in the
chat", corrections. People correct through the agent, so that a sentence never
parts from its evidence. Out, each with its reason in the issue: a list of subagents (the window
has no feed of them), many agents on one investigation, running one again,
sharing by web link, a page on the iPhone, dashboards and tickets as evidence,
and a second look that Nessa itself checks.

## Who owns what

| Fact or decision | Owner |
| --- | --- |
| Whether the claims form a chain, and which state allows what | `nessa-artifacts-core::investigation` |
| The file's shape, its limits, and joining an update to what was there | `nessa-chat-artifacts::investigation` |
| Whether a quote is in a file, and on which line | `nessa-artifacts-core::investigation` over the bytes `ChatArtifacts::read_folder_file` reads |
| Who may write it | Cedar `PublishFile`, as for `publish_file` |
| Versions, order of writes, repeats | `nessa-artifacts`, as for every artifact |
| What the window reads and shows | `src/desktop/workspace/model/investigation/` |

## Waits and failures

| What can go wrong | What happens |
| --- | --- |
| The turn ended | `lease_ended`, nothing written; a page that was still looking says "Not finished" |
| A file takes too long to read | `timed_out` after two minutes, nothing written |
| Four files are being read already | `busy` |
| A quote is not in its file, or words said to be absent are there | `quote_not_found` or `not_absent`, with the place in the call, nothing written |
| Two updates of one investigation at once | One after the other in the chat's publish lock; both land |
| The answer to a call is lost and it is sent again | The first version is answered |
| 200 versions | `version_cap` |
| The window cannot read the file | One line that says so; the chat and the rest of the window go on |

## Requirements

- **INVESTIGATE-001**: What an agent hands in is checked whole before anything is written: ids differ, a cause is another claim that exists and no claim causes itself through others, every claim has evidence, `found`, `likely` and `several` have an answer and `looking` and `not_found` have none, a fix that was tried and did not hold is never `found`, links are http or https, and every list and text keeps to its limit. A refusal names the rule and the place, and writes nothing.
  Required scenarios: every-rule-is-refused-by-name, every-state-with-every-answer-and-try, every-graph-of-three-claims, nothing-is-written
- **INVESTIGATE-002**: A quote that names a file is looked up by Nessa in the chat's folder and kept with its line number, how many lines have it, and the lines around it; words said to be absent are looked for in the whole file. What is not so is refused, and so is a file that is not text. An agent cannot say by itself that Nessa looked something up.
  Required scenarios: quote-is-kept-with-its-place, quote-that-is-not-there-is-refused, absent-words-that-are-there-are-refused, a-file-outside-the-folder-is-refused, an-agent-cannot-mark-its-own-evidence
- **INVESTIGATE-003**: An update changes the parts it gives and leaves the rest. Evidence given again is looked up again, and stays as it was found when its file or its line has gone since. A new answer, or an answer taken back, clears the summary and the next step; that, or a claim that says something else or lost evidence from a file, clears what was tried and the second look, unless the same call gives them. Updates sent at once all land, a call sent again answers its first version, a second investigation never lands on the first one's name, and an agent can read back what it wrote.
  Required scenarios: an-update-keeps-the-rest, what-was-tried-goes-with-what-was-said, evidence-outlives-its-file, updates-at-once-all-land, a-repeat-answers-the-first-version, a-taken-name-is-refused, an-agent-reads-it-back
- **INVESTIGATE-004**: Only `show_investigation` makes this kind. A file named `*.investigation.json` that is published is plain data and never lands on an investigation's name, and an app cannot save one or use such a name.
  Required scenarios: a-published-file-is-plain-data, an-app-cannot-save-one
- **INVESTIGATE-005**: The window reads the file as untrusted: one that is not the format, or is past the limits, shows one line instead of a page, and what the gateway writes is what the window reads, by the gateway's own limits and words, which the window gets generated.
  Required scenarios: what-the-gateway-writes-is-read, the-window-keeps-the-same-limits, broken-files-are-refused
- **INVESTIGATE-006**: The page says only what the record holds: whether the answer was tried, that the agent stopped before it was done, every link between claims and which links in the chain are guesses, which words Nessa found itself and which the agent copied or worked out, and that nobody tried to prove it wrong when nobody did.
  Required scenarios: words-for-every-state, chain-from-what-was-seen-to-its-causes, every-link-of-every-graph-is-drawn, only-the-turn-that-wrote-it-is-looking
- **INVESTIGATE-007**: An investigation opens from its card in the chat, follows new versions without a press and keeps opened lines open, and a line opens to the words in the log.
  Required scenarios: an-agent-investigates-while-a-person-watches
- **INVESTIGATE-008**: "Ask in the chat" writes the next step in the composer beside the page and sends nothing. Words already in the composer stay.
  Required scenarios: the-next-step-joins-the-words-in-the-composer
- **INVESTIGATE-009**: Pointing at a run in the history says what happened in words that float over the page; nothing on the page moves. Saurav, 2026-12-31, on the prototype, where the words wrapped and pushed the runs away from the pointer: "thers flickering going on".
  Required scenarios: pointing-at-a-run-moves-nothing
- **INVESTIGATE-010**: An agent can correct anything on the page, in the same turn or a later one, by giving only what was wrong. A claim that is there keeps every part the call leaves out, its evidence as it was found included. A claim that was tied to its causes needs its tie again when its sentence, its causes or a cause's sentence change, so that the page never calls a new link tested, or a guess firm; a tie that is given takes the old note with it. The now line, the summary, the time, the history, the next step, what was tried and the second look can each be taken back. A new claim still needs its sentence and its evidence. Every version before the correction is kept. Saurav, 2027-01-01: "in case agent finds any mistakes and corrects it or has the ability to alter things it should be able to".
  Required scenarios: a-correction-changes-only-what-it-names, a-changed-link-says-again-how-it-is-known, a-new-claim-says-something-and-has-evidence, what-was-wrong-can-be-taken-back
- **INVESTIGATE-011**: An opened step has "Not right? Tell the agent", which quotes the step in the composer beside the page, ready for the person to say what is wrong, and sends nothing. The agent's correction shows in the open page by itself. Pressing or pointing at a step covers all its words, the line under it included.
  Required scenarios: a-step-is-quoted-for-the-person-to-finish, a-person-says-a-step-is-not-right

## Plan

- [x] `core` Chain, states and looking up words, with no I/O.
- [x] `tool` The file, its limits, updates, and `show_investigation`.
- [x] `kind` The library kind, its name, icon and words.
- [x] `view` Reader, page, gallery states and a sample.
- [x] `eval` The story of a person watching.

## Verification

- Rust: `cargo test -p nessa-artifacts-core -p nessa-chat-artifacts -p nessa-chat-ports -p nessa-agent-tools` holds 001 to 005 and 010.
- Window model: `pnpm vitest run src/desktop/workspace/model/investigation` holds 005, 006 and the words of 011.
- `pnpm eval --only INVESTIGATE-007` (and 008, 009, 011) in Chromium. The stories were not run in WebKit.
- The gallery "Artifacts/Investigation" has every state at 1100, 640 and 400 px in light and dark.
