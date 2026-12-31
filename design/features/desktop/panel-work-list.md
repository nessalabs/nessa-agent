# The panel's list of what the agent did

## User intent

Saurav, 2026-12-31, about "Ran 5 tools" in the menu-bar panel: "instead of saying
mcp.nessa.shell completed if its nessa shell used show the reason for it", "show
these in markdown", and about a line `::browser-complete{title="…"}` in an answer:
"lets hide things like these or show these properly in those details". Also: "the
composer color is being hidden".

Tracking issue: `#3277`.

## Observations and assumptions

- The main window already names a step of Nessa's shell by its reason, from
  `src/conversation/model/tool-input.ts`. The panel reads the same rule.
- Codex writes lines such as `::git-push{cwd="…"}` for its own app, which draws or
  hides them. Their form is in Codex's
  [assistant_directives.rs](https://github.com/openai/codex/blob/main/codex-rs/tui/src/assistant_directives.rs).
  New names appear without notice, so the form is recognised and not a list of names.
- A `::code-comment` line carries a review comment in its `body`. Hiding it would
  lose what the agent found, so a line with a body stays as it was written.
- The panel's own tint made its background as dark as the message box.

## Requirements

- **PANELWORK-001** [test]: A step of Nessa's shell is named by the reason the agent gave and opens on its command. Any other tool of a server is named by what it is called, in plain words. How a step ended is said only when it did not complete.
- **PANELWORK-002** [test]: What the agent thought is drawn as markdown.
- **PANELWORK-003** [test]: A line an agent wrote only for its own app is not shown in an answer, in the panel or in the main window, also while it is being written. In the panel its title is a line in the list of steps. One inside a sentence or a code block stays, and so does one that carries a comment to read.
- **PANELWORK-004**: The message box is told apart from the panel behind it and from the answers above it, in both themes.
  Required scenarios: message-box-stands-out
  Tier: merge

## Plan

- [x] `list` Names, markdown and marker lines.
- [x] `box` The message box's own colour.

## Verification

- `src/conversation/model/answer-markers.test.ts`
- `src/conversation/model/tool-input.test.ts`
- `src/conversation/ui/agent-transcript-view.test.ts`
- `src/conversation/ui/work-activity.test.tsx`
- `verification/eval/desktop/stories/panel-message-box-stands-out.ts`
