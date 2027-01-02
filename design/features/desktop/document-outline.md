# An agent's document starts with its outline

## User intent

Someone asks an agent for a plan, a report or some research. Within moments a
document is there with its title and headings. They open it and watch the agent
fill in one section after another. They can see what is still to come, write in
it themselves meanwhile, and ask for another section or order before the work is
done. When the agent stops, what is left is an ordinary document.

## Sources

- Saurav, 2027-01-01 10:19Z: "when the agents write an artifact doc can we have
  outline written to it first and shown like this", "the user can ask the agent
  to write, sure, but just in general". The picture with it shows a document
  with its title, the first heading faint under the agent's name, and the later
  headings small, faint and in brackets.
- Tracking issue `#3477`.

## Observations and assumptions

- An agent's `edit_artifact` already lands in the live text of an open document
  ([LIVEDOC-017](../gateway/live-docs.md)), so a section shows as it is written.
- An agent does what it is told most of the time, not always. It can write a
  whole document at once, leave a section empty, or stop halfway. None of these
  may leave a document that looks broken.
- An agent writes one version for each section
  ([LIVEDOC-002](../gateway/live-docs.md)), and a document holds 200.

## The states

Nothing is stored. What a heading shows is worked out from two facts each time
it is drawn: the document's blocks, and whether the turn that wrote the newest
version is still running.

```mermaid
stateDiagram-v2
    [*] --> Plain: no turn is writing it
    [*] --> Later: a turn is writing it, nothing under the heading
    Later --> Next: every empty section before it is done
    Next --> Plain: text stands under it, or the turn ended
    Later --> Plain: text stands under it, or the turn ended
    Plain --> Next: its text was taken out while the turn runs
    Plain --> Later: its text was taken out while the turn runs
```

| State | What the person sees |
| --- | --- |
| Next | The heading, faint, with the agent's name above it. |
| Later | The heading as a small faint line in brackets. |
| Plain | An ordinary heading. |

## Who owns what

| Fact | Owner |
| --- | --- |
| The headings and the text | the live document ([Live documents](../gateway/live-docs.md)) |
| Which sections are empty, and which is the first | nessa_ui's `document-editor/unwritten.ts` |
| Whether a turn is writing it, and the agent's name | `src/desktop/workspace/model/outline-writer.ts`, from the chat and the newest version |
| That agents start with an outline | Nessa's instructions in `composition/agent.rs` |
| How they write one | `publish_file`'s description |
| When the turn began, on the clock that stamps the versions | the gateway, as `runningSinceOnGateway` in the chat's summary |

## Requirements

- **OUTLINE-001**: Every agent is told, in Nessa's own instructions at launch, to publish a document with several sections as its title and headings first, and to fill the sections in from top to bottom with `edit_artifact`. How to do it is said once, in `publish_file`'s description.
  Required scenarios: agent-told-to-start-with-headings
- **OUTLINE-002**: While the agent works, an open document shows its empty sections faint and the first of them under the agent's name. A section turns plain as its text arrives, without opening the document again. When the turn ends, a section that was never written is a plain heading, and the document's text is exactly what was written.
  Required scenarios: filled-in-while-open, filled-in-while-open-in-webkit
- **OUTLINE-003**: The agent is named only while the turn that wrote the newest version runs. A document from an earlier turn, or one whose newest version is a person's, shows plain headings whatever the chat is doing.
  Required scenarios: every-case, turn-running, no-turn-running, newer-version-still-loading

## Decisions

- **No mark in the Markdown.** A placeholder in the text would stay behind when
  an agent stops halfway, and would be copied, shared and exported.
- **The name stands at the first empty section, not at the agent's caret.** An
  agent has no caret: its edits arrive whole. An agent that fills in sections
  out of order is shown at the first empty one all the same.
- **The document does not open by itself.** The card shows in the chat as soon
  as the outline is published, and the person opens it.
- **The file in the folder stays the outline.** The document goes on in Nessa,
  as with every `edit_artifact`. A later reminder to show a file never asks for
  one whose bytes were a version of the document already
  ([NUDGE-002](named-file-nudge.md)), so the outline can't come back over it.
- **A version counts as the running turn's from one second before the turn
  began.** The two times can come from different clocks on the gateway, as for
  an [investigation](investigations.md). So when a new turn starts within a
  second of the last edit, an outline that the earlier turn left unfinished
  shows the same agent's name until the turn ends or another version lands.
- **When a person's typing becomes the newest version, the headings are plain
  until the agent's next edit.** Who wrote the newest version is the one fact
  that says whose document it is.

## Out of scope

HTML pages and dashboards, the iPhone app and the shared page on the web (both
show the headings plain), a notice for an agent that leaves sections empty, and
waiting for a person to approve the outline before the agent goes on.

## Verification

- `verification/eval/desktop/stories/document-outline-agent-told.ts` with mock
  Claude, which repeats the instructions it was given.
- `verification/eval/desktop/stories/document-outline-filled-in.ts` with mock
  Codex and a Chromium window on a real gateway, and its `-webkit` copy.
- `src/desktop/workspace/model/outline-writer.test.ts` goes through every case.
- nessa_ui's `unwritten.test.ts` goes through every document of up to six blocks.
- `spec_outline_001_agent_told_to_start_with_headings` in
  `crates/nessa-server/tests/conversation/launch_configuration.rs`.
