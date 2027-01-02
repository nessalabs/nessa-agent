# Choose where a new chat works

## User intent

A person who works with Git picks, before the first message, where a new chat
works: in the project's folder, or in a worktree of its own that starts from a
branch. The choice stands under the message box, on the left of access and the
model. Somebody who doesn't use Git never meets it: their chats are kept apart
without a question, and each ends with one button that adds its work.

Sources, each quoted where a rule below rests on it:

- [Issue 3299](https://github.com/nessalabs/nessa-agent/issues/3299): "features
  only in advanced mode", and the model "below the composer next to" the place.
- [Choose where a new chat works](../../../docs/state/services/desktop/workspace/chat-base-choice.md):
  the states of the choice and the three rules its model checks.
- Saurav, 2027-01-02, on where chats work: "each chat can be if the user chooses?
  and i think we should make that in the prefrence"
  ([issue 3534](https://github.com/nessalabs/nessa-agent/issues/3534)).
- [A chat's base](../gateway/chat-base.md): what the gateway does with a branch and
  a worktree, and when it refuses one.

## Observations and assumptions

- The gateway tells which branches a project's repository has. An answer that the
  folder is no repository means there is nothing to choose.
- The gateway makes a chat once, with the place its creation named. It never says
  the place of a chat that is there, so the choice is shown only before.
- A gateway that makes no worktrees refuses a place with
  `environment_not_configured`. An organization's gateway is one.
- The usual place is one choice for the window, kept on the device. It is not the
  gateway's: the window acts on it, before a gateway is asked for anything.
- What a chat asked for is on the disk before the app stops. If the app stops in the
  instant between, a message sent again can name another branch, and the gateway
  refuses a second chat of the same name with another place.

## Requirements

- **BASECHOICE-001**: While the feature "Worktrees" is on, a new chat in a project whose folder is a Git repository with a branch shows its place, which starts as the usual one (BASECHOICE-007). Simple mode, a project without a repository, and a chat that was made show nothing. A worktree chosen before switching to Simple mode stays visible, because the chat will start in it. The branches are read again each time the projects are listed again, as after the gateway was away, and branches that could not be read are never shown as the whole list.
  Required scenarios: branches-read, one-chip-left-of-access, picks-a-branch, nothing-to-choose, offered-for-a-repository-in-advanced, only-where-offered, no-repository, read-again-after-reconnecting, newest-read-counts, a-later-read-fails

- **BASECHOICE-002**: A chat with its own worktree is made with the chosen branch and works in a new folder. A chat in the project's folder names no place, so it is made as it always was.
  Required scenarios: own-worktree-is-sent, project-folder-sends-nothing, gateway-gets-the-place, own-worktree-in-the-window

- **BASECHOICE-003**: All tries of a first message name the place that is shown. The place can't change while one is on its way, opens again only when the gateway refuses the place itself and no other message is on its way, and stays after no answer, also when a later try is refused.
  Required scenarios: held-while-asked, refused-opens-again, another-message-on-its-way, no-answer-keeps-the-place, closed-while-asked, project-joined

- **BASECHOICE-004**: The place comes back with an unstarted chat after a restart. After a restart with any of its messages on the way, the place can't change, also when an earlier message was refused. A chat an older window sent a message for keeps the project's folder. A chat moved to another project before it starts goes back to the usual place in that project.
  Required scenarios: comes-back, second-message-on-its-way, failed-before-it-was-asked, kept-without-a-place, another-project

- **BASECHOICE-005**: A refused place is named beside the message in a few words, the message stays, and it can be sent again from another place. When what an earlier try left is in the way of a chat in the project's folder, the words say that instead.
  Required scenarios: refusal-words, earlier-worktree-in-the-way, refused-branch-in-the-window

- **BASECHOICE-006**: In Simple mode a new chat's first message leaves the place to the gateway, which gives the chat its own worktree when nothing in the project is uncommitted (CHATBASE-010). The window shows no place, and says nothing about worktrees even when the message is refused because an earlier try is in the way. A worktree chosen before switching to Simple mode is still the one that is sent. All tries ask the same, also after switching modes or a restart, until the gateway refuses the place.
  Required scenarios: left-to-the-gateway, later-tries-ask-the-same, refused-asks-anew, asks-the-same-after-a-restart, simple-mode-in-the-window, open-edits-in-the-window

- **BASECHOICE-007**: Settings, Chat, Worktrees has "New chats work in": Project folder, which it is until a person picks, or Own worktree. A new chat starts in that place, and an own worktree starts from the branch the project's folder is on. Until its first message, a chat nobody picked a place for follows the setting and that branch. A place picked for one chat stays and changes nothing for the others. The setting holds only while "Worktrees" is on, so never in Simple mode, and a chat works in the project's folder when that folder has no repository or is on no branch, as during a rebase, or is on an organization's gateway. Threads follow THREADBRANCH-003 and not this.
  Model rules: desktop-workspace-chat-base-choice#StartsInUsualPlace
  Required scenarios: the-setting, only-with-worktrees-on, starts-in-the-usual-place, a-pick-stays, follows-a-change, where-it-does-not-apply, usual-place-in-the-window

- **BASECHOICE-008**: While own worktree is the usual place, a first message that is sent before the project's branches are read waits for them, wherever it was sent from. It never goes to the project's folder instead. When they can't be read, the message stays and says so, no chat is asked for, and sending it again reads them again. Branches read earlier, or by another read meanwhile, are enough. Messages sent while it waits go in the order they were written.
  Model rules: desktop-workspace-chat-base-choice#StartsInUsualPlace
  Required scenarios: waits-for-the-branches, the-setting-changes-meanwhile, branches-not-read, another-read-answers, sent-in-order, a-later-read-fails, restart-before-it-was-asked

## Waits

| While this is out | What can change | What happens |
| --- | --- | --- |
| The branches, for the menu | A newer read answers first | The older answer is dropped |
| The branches, for a first message | The setting, or the chat's project | The place is worked out again at once when the setting changes, else after the answer |
| | The message is taken back | Nothing is sent |
| | The app stops | The place is still open, and sending again reads the branches |
| | The read fails | The place is worked out again, and the message stays, with the reason, only if the branches are still needed |
| | Another message is sent | It waits for the same read, and goes after the first |
| The first message | The setting, the branch | The place that was asked for stays (BASECHOICE-003) |

## Plan

- [x] `model` TLA+ model `docs/state/tla/services/desktop/workspace/ChatBaseChoice.tla`
  with controls in `scripts/state-docs/probes/chat-base-choice.mjs`.
- [x] `unit` `src/desktop/workspace/adapters/store/base-commands.test.ts` and
  `kept-drafts.test.ts` for sending, refusals, no answer and restarts, and
  `usual-place.test.ts` for the usual place.
- [x] `component` `src/desktop/ui/composer-base.test.tsx` for the control and
  `src/desktop/workspace/ui/panes/composer-base.test.tsx` for when it is offered.
- [x] `eval` Stories `chat-base-offered.ts`, `chat-base-own-worktree.ts`,
  `chat-base-refused.ts`, `chat-base-usual-place.ts`, `chat-base-by-itself.ts` and `chat-base-open-edits.ts` in `verification/eval/desktop/stories` on a local world
  with the Chromium window and a mock agent.

## Verification

- `src/desktop/workspace/adapters/store/base-commands.test.ts`
- `src/desktop/workspace/adapters/store/usual-place.test.ts`
- `src/desktop/workspace/model/chat-base.test.ts`
- `src/desktop/settings/ui/worktree-settings-rows.test.tsx`
- `src/desktop/workspace/adapters/store/kept-drafts.test.ts`
- `src/desktop/workspace/adapters/gateway/channel-gateway.test.ts`
- `src/desktop/workspace/adapters/gateway/gateway-source.test.ts`
- `src/desktop/workspace/ui/failure-copy.test.ts`
- `src/desktop/ui/composer-base.test.tsx`
- `src/desktop/workspace/ui/panes/composer-base.test.tsx`
- `verification/eval/desktop/stories/chat-base-offered.ts`
- `verification/eval/desktop/stories/chat-base-own-worktree.ts`
- `verification/eval/desktop/stories/chat-base-refused.ts`
- `verification/eval/desktop/stories/chat-base-usual-place.ts`
- `verification/eval/desktop/stories/chat-base-by-itself.ts`
- `verification/eval/desktop/stories/chat-base-open-edits.ts`
