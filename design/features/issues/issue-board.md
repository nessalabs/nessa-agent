# Issues: the Issues layout, its board, list, peek and page

## User intent

Issues is a third workspace layout, chosen in Settings › Workspace › Layout,
isolated and removable (Saurav, 2026-11-29). It shows one project's issues,
or every project's, as a board or a list, and one issue as a page or a peek
(issues-view: `docs/state/services/desktop/workspace/issues-view.md`). The
Issues view has no right panel (Saurav, 2026-11-30), and it is quiet: no
key-hint strip, no ⌘↵ chips, no empty-state subtext (Saurav, 2026-12-01). A
new task starts work on the picked agent at once (#1593).

Moving a card asks the gateway; the card shows where it was dropped until the
answer comes, settles there when the move is taken, goes back and says why
once when it is refused, and is never retried by itself; cards cannot be
dragged while the board is not live (issues-board-moves:
`docs/state/services/desktop/workspace/issues-board-moves.md`). The peek and
the page follow their card: a new comment on the issue shows there
(issues-board-moves).

An issue page lists the issues directly under it with how many are done,
from the parent's own tally, including children closed long ago, which stay
off the board (issues-sub-issues:
`docs/state/services/desktop/workspace/issues-sub-issues.md`). The sidebar
shows Tasks with the open count of every project, and lists the projects
without counts (issues-counts:
`docs/state/services/desktop/workspace/issues-counts.md`).

## Requirements

- **IBOARD-001**: Settings › Workspace › Layout offers Issues as the third layout; choosing it opens the sidebar on Tasks, and choosing three columns again brings the person back to their chat.
  Required scenarios: issues-layout-opens-on-tasks, three-columns-brings-the-chat-back
  Tier: full
- **IBOARD-002**: Tasks shows the issues as a list grouped by status with each group's count, or as a board with one column per status and its count, every status side by side with no tabs (the list keeps its tabs), and a click on a card or Enter on a row opens that issue's page, and Back returns to where it was opened.
  Required scenarios: list-groups-issues-by-status, board-columns-hold-their-cards, page-back-returns-to-the-list
  Tier: full
- **IBOARD-003**: New task in a project's Tasks is one prompt and the agent to hand it to; the task it opens shows with its number under Working, led by a new thread on that agent.
  Required scenarios: new-task-shows-its-number-and-lead
  Tier: full
- **IBOARD-004**: A card moved to another column settles there once the gateway takes the move; a refused move puts the card back where the issue is and says why once; and while the board is not live no card can be moved.
  Required scenarios: moved-card-settles-in-its-column, refused-move-goes-back, board-not-live-refuses-moves
  Tier: full
- **IBOARD-005**: The peek of a card shows the issue's description and newest entries, follows the card when someone comments, and Escape closes it with focus back on the list.
  Required scenarios: peek-shows-a-new-comment, escape-closes-the-peek-to-the-list
  Tier: full
- **IBOARD-006**: An issue's page lists the issues directly under it with "k of n done" from the parent's own tally, ordered by status with closed ones last, a child closed long ago among them but not on the board, and a row opens that child's page; the rows and the tally follow when a child changes.
  Required scenarios: tally-follows-a-child-done, long-closed-child-is-listed-not-on-the-board, sub-issue-row-opens-its-page
  Tier: full
- **IBOARD-007**: The Issues sidebar shows Tasks with the open count of every project and lists each project without a count, and a new task in any project is counted in Tasks.
  Required scenarios: new-task-is-counted-in-the-sidebar
  Tier: full
- **IBOARD-008**: The Issues layout is quiet: no right panel or its toggle, no key hints or ⌘↵ chips, and no empty-state subtext, such as a "No comments yet." line on a new task.
  Required scenarios: issues-view-shows-no-right-panel, task-page-shows-no-empty-lines
  Tier: full
- **IBOARD-009** [model]: In the model of the person moving cards on a live feed while someone else changes them and answers land in any order, the copy never goes back and a drag never writes into it, a card is drawn moved only while its move waits and every waiting move is drawn, and the peek never goes back and while live is as new as its card or a read of it is out.
  Model rules: desktop-workspace-issues-board-moves#NeverBackwards, desktop-workspace-issues-board-moves#HeldIsReal, desktop-workspace-issues-board-moves#OverlayHasRequest, desktop-workspace-issues-board-moves#PendingIsShown, desktop-workspace-issues-board-moves#PeekNeverBackwards, desktop-workspace-issues-board-moves#PeekFollows
  Tier: pr
- **IBOARD-010** [model]: In the model of children moving in and out of a parent while its page opens, closes and reloads, a row never goes back, a held card's parent is the store's, complete rows hold every child the feed has passed, and the board shows only recent issues. The model's `SameVersion` and `ForeignDropped` have no negative control (the page names the property test as their control), so they are not bound here.
  Model rules: desktop-workspace-issues-sub-issues#ListNeverBackwards, desktop-workspace-issues-sub-issues#MembershipTrue, desktop-workspace-issues-sub-issues#CompleteIsComplete, desktop-workspace-issues-sub-issues#NoBoardLeak
  Tier: pr

## Chaos envelope

- IBOARD-004: a dropped connection before a move's answer (the card goes
  back and the resumed feed moves it if it was taken; issues-board-moves).
  Jitter on client connections.
- IBOARD-005, IBOARD-006: jitter on client connections, so reads answer out
  of order (issues-board-moves, issues-sub-issues).
- The rest: quiet.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issueBoard.mjs | Issues chosen in Settings; back to three columns | IBOARD-001 issues-layout-opens-on-tasks, three-columns-brings-the-chat-back | window |
| stress-steps/issueBoard.mjs | a new task opened on a project's board | IBOARD-003 new-task-shows-its-number-and-lead | window, agent turn |
| stress-steps/issueBoard.mjs | moved from Todo to Backlog | IBOARD-004 moved-card-settles-in-its-column (columns are generator parameters) | window |
| stress-steps/issueBoard.mjs | two sub-tasks made on the gateway; rows and done tally follow the feed in the peek | IBOARD-006 tally-follows-a-child-done | window |
| stress-steps/issueOwner.mjs | the window shows each new task with its number, the second higher | IBOARD-003 new-task-shows-its-number-and-lead (order is ISSUE-001) | window |
| stress-steps/issueSidebar.mjs | the sidebar opens on Tasks | IBOARD-001 issues-layout-opens-on-tasks | window |
| stress-steps/issueSidebar.mjs | a task made in a project's Tasks tab is counted in Tasks | IBOARD-007 new-task-is-counted-in-the-sidebar | window |
| stress-steps/issueSidebar.mjs | the task's page opens from Tasks | IBOARD-002 page-back-returns-to-the-list | window |
| stress-steps/issueSidebar.mjs | the sidebar has no Agents row | none: see assumptions | window |
| stress-steps/projectTabs.mjs | a board column holds its cards and a click on a card opens it | IBOARD-002 board-columns-hold-their-cards, page-back-returns-to-the-list | window |
| issues-board.mjs list | opens on Tasks, grouped, with tab counts; no right-panel toggle | IBOARD-002 list-groups-issues-by-status, IBOARD-008 issues-view-shows-no-right-panel | window |
| issues-board.mjs list | j/k move the active row; rows inset in the title's column; the age column fits "Yesterday" | none: see assumptions (keys; mock parity) | window |
| issues-board.mjs create | New task is one prompt and creates a row under Working led by the default agent | IBOARD-003 new-task-shows-its-number-and-lead | window, agent turn |
| issues-board.mjs peek, peek-escape | Space peeks with the description read; Escape closes, focus back on the list | IBOARD-005 escape-closes-the-peek-to-the-list | window |
| issues-board.mjs page, board-open | Enter or a click opens the page; Back returns | IBOARD-002 page-back-returns-to-the-list | window |
| issues-board.mjs sub-issues | "1 of 5 done", rows by status with the long-closed child last; a row opens its page; that child is not on the list | IBOARD-006 long-closed-child-is-listed-not-on-the-board, sub-issue-row-opens-its-page | window |
| issues-board.mjs board | five columns with counts; a column is as tall as its cards | IBOARD-002 board-columns-hold-their-cards | window |
| issues-board.mjs move | Space, Left, Space moves the new card to Todo and it settles | IBOARD-004 moved-card-settles-in-its-column | window |
| issues-board.mjs settings | Settings › Workspace › Layout offers Issues third | IBOARD-001 issues-layout-opens-on-tasks | window |
| issues-board.mjs project | the sidebar has no Agents row and offers New project | none: see assumptions | window |
| issues-board.mjs virtual, narrow | a column of thousands draws a screenful; at 900px the board gives way to the list | none: see assumptions | window |
| issues-board.mjs console | no console error | run-level check, not a rule | window |
| task-page-shots.mjs quiet | no "No comments yet." line; the comment button never looks disabled; the box keeps the rail's column | IBOARD-008 task-page-shows-no-empty-lines; the rest is mock parity | window |
| task-page-shots.mjs empty send | an empty or blank comment sends nothing and focus stays in the box | none: see assumptions | window |
| task-page-shots.mjs shots | task page beside the mock in both themes | visual coherence review and mock parity (Saurav, 2026-11-29), not a rule | window |

## Assumptions for Saurav

- Agents row: the old sidebar checks assert the Issues sidebar has no Agents
  row, while the 2026-12-01 decision says the Agents sidebar row shows just
  the number. Is there an Agents row in the Issues sidebar?
- The narrow fallback (board gives way to the list at 900px) and drawing at
  most a screenful of a long column have no stated source. Keep them as rules
  (the second as a performance budget), or drop them?
- Keys on the list (j/k, Space, Enter, Space-Left-Space to move) are inputs,
  so they become generator parameters, not rules. Confirm they are wanted.
- Exact sizes (36px rows, an 80 by 3 bar, a 440px sheet, tab widths) are mock
  parity for the visual review, not checks. Confirm.
- An empty or blank comment sends nothing and leaves focus in the box (old
  task-page-shots and issue-decisions checks). No source states it. Make it
  a rule?
- New project offered from the Issues sidebar: the source decision says the
  issue source is chosen in New project, but not that the Issues sidebar
  offers it. Keep it as a rule?
