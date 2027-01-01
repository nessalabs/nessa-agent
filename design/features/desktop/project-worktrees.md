# Feature: A project's worktrees

## User intent

Saurav, 2027-01-01: "i dont see the worktrees on the projects how can i see that". The list in
Settings shows the ones in use only as a number and a size. Saurav asked for a list on each
project, shown by the preset for coding.

## Requirements

- **PROJWT-001**: A worktree belongs to the project its chat is in. When Nessa's window doesn't know the chat, as after it was deleted, it belongs to each project whose folder is in the repository the worktree was made from.
  Required scenarios: whose-it-is, every-computer
- **PROJWT-002**: A project's settings have the page Worktrees while the feature "Worktrees" is on, which the preset Coding turns on. A project on a team's server has none. Without worktrees the page says so, and how a chat gets one.
  Required scenarios: only-while-on, none-on-a-team-server
- **PROJWT-003**: One in use shows its chat, branch and size. Pressing it opens the chat and closes the settings. One whose chat the window doesn't list shows its branch, and doesn't open.
  Required scenarios: opens-the-chat, in-the-window
- **PROJWT-004**: Kept and removed ones show their branch, and can be removed and brought back as [the list in Settings](../gateway/worktree-list.md) does it.
  Required scenarios: remove-and-bring-back
- **PROJWT-005**: When the list can't be read, the page says so and can read it again. When a computer lists only some of its worktrees, the page says there may be more. It reads again when the window comes to the front.
  Required scenarios: unread, reads-again-in-front
- **PROJWT-006**: A project can have chats on several computers: this one, and each where the project also lives or one of its chats was moved. The page lists the worktrees of each, and names the computer. One that isn't connected is named as offline, and is read once it is back. A moved chat is the same chat here as everywhere in the window.
  Required scenarios: every-computer, a-moved-chat

## Plan

The gateway's list stays the one owner of which worktrees there are, and the chats' store of
which project a chat is in. The page joins the two whenever either changes, and keeps nothing.
Reading, removing and bringing back are the code of the list in Settings.

Left out: worktrees a person made with `git worktree add`, which Nessa's list doesn't know.

| While waiting for | What can happen | What the page does |
| --- | --- | --- |
| The list | The window asks again, or the page closes | Only the newest answer counts |
| The list | A computer goes away | Its rows give way to "Offline", and are read anew when it is back |
| A size | The list is read again | The sizes are asked for again, and the old answer is dropped |
| Remove or Bring back | It fails, or the answer is lost | Says so on the row, and reads the list again |

Joining costs O(worktrees) for each change in the chats while the page is open. Sizes are asked for one at a time.

## Verification

- PROJWT-001: `src/desktop/settings/model/worktree-list.test.ts` and `src/desktop/workspace/model/project-join.test.ts`.
- PROJWT-002 to 006: `src/desktop/workspace/ui/channel-settings/channel-settings.test.tsx`.
- PROJWT-003 and 004 through the whole app: `verification/eval/desktop/stories/project-worktrees.ts`.
