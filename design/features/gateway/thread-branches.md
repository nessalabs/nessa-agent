# Feature: A branch for each thread

## User intent

Saurav, 2026-12-30: a setting for each project that says whether a new branch is made for
each task. The plan he agreed to adds the reason: threads that share a folder can overwrite
each other, and nobody can tell their changes apart.

## Requirements

- **THREADBRANCH-001**: A thread that a chat starts on this computer, in a project, gets a worktree and a branch of its own, from the last commit in the folder of the chat that started it. It gets one in the cases in which a chat gets its own place by itself (CHATBASE-010), looked at in that chat's folder. Otherwise it works in that chat's folder. A thread is never refused for it, except where CHATBASE-010 refuses a message.
  Model rules: gateway-thread-places#NothingLeftOut, gateway-thread-places#AlwaysStarts
  Required scenarios: a-thread-of-the-coordinator, a-thread-of-a-thread, open-work-keeps-the-folder, a-refused-thread-keeps-no-worktree, an-agent-that-does-not-start, an-unreadable-record-keeps-the-folder, a-chat-in-no-project, from-the-starters-last-commit, two-threads-at-once
- **THREADBRANCH-002**: A chat's folder is its own worktree, else that of the nearest chat above it that has one, else the project's. What Nessa shows or changes for a chat's work goes by that: the branch it is compared with, adding to the project, undoing and setup. A chat's work can be added while threads in other worktrees are running, but not while one runs where its work goes: in the folder of the chat that started it.
  Model rules: gateway-thread-places#FoundWhereItWorks, gateway-thread-places#ItsFolderIsThere, gateway-thread-places#NoWorkIsCleared
  Required scenarios: the-nearest-worktree, a-running-thread-elsewhere, nothing-runs-where-the-work-goes, the-project-of-a-thread-of-a-thread
- **THREADBRANCH-003**: Each project has the setting "New branch for each task", on at first. Off, new threads work in the folder of the chat that starts them. Threads that are there stay where they are. A change is written down with who made it. A project that stands for one on another computer has it off and can't turn it on: a chat's work travels between computers as one folder, so its threads work in that folder. The same goes for the project that a thread sent to another computer gets there.
  Model rules: gateway-thread-places#OnlyWhenWanted
  Required scenarios: turned-off, kept-with-the-project, the-change-is-written-down, a-project-for-another-computer, a-thread-on-another-computer, over-the-gateway
- **THREADBRANCH-004**: A thread with its own worktree is told its folder and that it has a branch of its own, to commit there and to name the branch when it reports. A chat in a project with the setting on is told that its threads may work on branches of their own, and to merge the ones it wants.
  Required scenarios: what-the-agents-are-told
- **THREADBRANCH-005**: A new branch of Nessa's is named after the first words of what was asked, at most five, followed by eight characters of the chat's id: `nessa/fix-the-login-button-1a2b3c4d`. Only words of Latin letters count, at most twelve letters long. Anything else, such as a number, a path or a key, is left out. When the words speak of a password, a secret, a key, a token, a pin or credentials, however they are written, none are used. With no such word it is `nessa/chat-` and the id.
  Required scenarios: a-name-from-the-first-words, the-first-words-of-a-new-chat, nothing-that-could-be-a-secret, no-words-to-use
- **THREADBRANCH-006**: The project's settings have the switch in Advanced mode only.
  Required scenarios: the-switch, simple-mode-has-none, in-the-window

## Plan

`WorkingCopies.start` is asked for a thread as it is for a chat whose place is left to Nessa,
with the folder of the chat that starts it. Who decides stays `OwnCopies`. The thread's
creation is kept without this choice, so asking again for the same thread is no conflict, and
a worktree an earlier try made is used as it is. Where the thread works is decided once, before
it is made. When it is refused after that, its worktree goes again. Once the thread is saved it
is there, also when its agent can't start: its chat and worktree stay. The Worktrees list in Settings shows them like any other.

A worktree of a thread of a thread belongs to the same project as the one above it. Nessa also
keeps the folder it began in, since that is where work added to its branch shows.

The chats' service finds a chat's worktree by going up from the chat to the ones that started
it, and asks at each for a worktree. The threads' own record of who started whom answers that.
This is O(depth) reads of one small file, and depth is small.

Each project keeps the switch beside the one for its coordinator.

A thread's work goes to the branch its worktree began at, as for any chat. For a thread of a
thread that is the branch of the thread above it, whose worktree is on it.

## Verification

- THREADBRANCH-001, 002 and 004: `crates/nessa-conversation/tests/conversation/parent_stop/thread_places.rs`.
- THREADBRANCH-001 with real Git, and 005: `crates/nessa-away/tests/away/by_itself.rs`.
- THREADBRANCH-003: `crates/nessa-conversation/tests/conversation/channels/own_branches.rs`,
  `crates/nessa-conversation-stores/tests/conversation/channel_store.rs` and
  `crates/nessa-gateway-sessions/tests/projects.rs`.
- THREADBRANCH-006: `src/desktop/workspace/ui/channel-settings/channel-settings.test.tsx`.
- Through the whole server: `verification/eval/turns/stories/threadbranch-two-threads-at-once.ts`.
- Through the window: `verification/eval/desktop/stories/thread-branches.ts`.
- The model: `docs/state/tla/services/gateway/ThreadPlaces.tla`.
