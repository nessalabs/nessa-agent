# A chat's card, shown when pointing at it

## User intent

A person with many chats rests the pointer on one, wherever it is listed or named, and sees at a glance how it is doing: whether it is working or needs them, which repository and branch it works on, and how its pull request stands. Moving down a list shows the next chat's card, so the card never gets in the way of the list. One click opens the chat's changes or the pull request.

Sources:

- Issue [#3304](https://github.com/nessalabs/nessa-agent/issues/3304), with Saurav's words of 2026-12-30: "for each chat when we hover over it anywhere would be nice to show PRs status [...] also would be nice to show branch repo is on if its a git repo that chat is workng on"; "i prefer the compact one [...] when i hover over them down i cant becuse the card kinda compact and takes that"; "its just that when we move down it should show other chat stuff". The fourth mock, one line per row and beside the chat, is the agreed design.
- [Browser tab preview](browser-tab.md) for the card of a browser tab, which this one shares its timing machine with.

## Observations and assumptions

- A chat works in one folder, so it has at most one repository and one branch. The folder may be shared: chats that work in the same folder show the same branch and pull request.
- The gateway already tells a chat's repository, branch and lines changed (`changes.list`). It did not say which GitHub repository that is, nor which pull request a branch is in. Both are added here.
- A pull request opened from a fork's branch is not found.
- GitHub reads go through the gateway's sign-in, its saved answers and its rate limit pause (`GithubConnections`). The window adds only how long it shows what it read. A sign-in changed from another window is noticed at the next read, within 60 seconds.
- The Changes view reads a chat's whole diff when it is opened. The card reads only the branch and the totals, so the two may differ for up to 60 seconds after an edit.
- With a keyboard, the card shows for the chat that a key moved the focus to, and describes it to a screen reader. Focus that a closing dialog or menu gives back to a chat shows no card: focus that follows Escape, Enter, Space or a shortcut was not moved there by the person. Its actions are also in the chat's own details, so Tab goes on to the next chat and not through every card.

## Where a chat is shown

| Place | Card |
| --- | --- |
| Sidebar rows of a project's chats and of Recents, rows of the chat list column | beside the list |
| The recent chats of a new tab | beside the pointer |
| A chat's tab | under the tab |
| A chat link or chat pill in a message | beside the text |
| The coordinator's tab, a task's row | none: the tab stands for the project and the row for the task |
| A project's Chats page | none: Saurav, 2026-12-30, on that page: "i dont think i like on hover these chats hwoing me those prs" |
| Agents overview tiles | none: the tile already shows what the chat is doing |
| Quick switcher and pickers | none: a person is typing there, and choosing closes them |
| The tab or row being dragged, and any row whose menu is open | none |

## States

### When the card shows

One owner, `stepCard` in `src/desktop/model/hover-card.ts`. It was the browser tab card's machine; it gains `parting`, for a card a person can point into.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Waiting: pointer enters a chat
    Idle --> Shown: pointer enters a chat within 400 ms of the last card
    Waiting --> Shown: 300 ms pass
    Waiting --> Idle: pointer leaves
    Waiting --> Waiting: pointer enters another chat
    Shown --> Shown: pointer enters another chat, the card swaps at once
    Shown --> Parting: pointer leaves the chat and the card
    Parting --> Shown: pointer is in the card, on its chat or between them
    Parting --> Idle: 250 ms pass
    Shown --> Idle: Escape, scroll, press, or the chat is gone
    Parting --> Idle: Escape, scroll, press, or the chat is gone
```

| While | This happens | Then |
| --- | --- | --- |
| Waiting on A | the pointer moves to B | A's timer changes nothing; B waits its own 300 ms |
| Shown for A | the pointer moves straight down to B | B's card at once, without motion |
| Parting from A | the pointer enters B | B's card at once |
| Parting from A | A's row is taken away | no card |
| Shown for A | the pointer crosses B on a line that ends in A's card | A's card stays; B's shows once the pointer turns away from it or rests 80 ms |
| Shown for A | A is pressed | no card until the pointer has left A and come back |
| Shown or waiting | the page scrolls | no card; once the pointer moves again, the chat now under it waits its full 300 ms |
| Shown or waiting for A | Escape is pressed | no card until the pointer has left A and come back |

### What the card says

One owner, `stepFacts` in `src/desktop/chat-card/model/chat-facts.ts`. Each read of a chat carries a number; an answer with another number than the chat's newest read is dropped.

| While | This happens | Then |
| --- | --- | --- |
| nothing read yet | the card shows | title and state at once; the rows come in as they are read. In the recent chats of a new tab, where the row already says both, the card waits for its first row |
| a read is out | the card moves on and comes back | the same read is used, none is added |
| read 2 is out | the answer of read 1 arrives | dropped |
| read 2 is out | rows of read 1 are shown | they stay until read 2 answers |
| read 2 answers another branch or repository | the pull request of read 1 is shown | it goes at once; the new branch's comes in |
| a read is out, or its rows are shown | the chat moves to another gateway | the read finishes on the gateway it began on; the next rest on the chat reads the new one, however fresh the rows are |
| the changes cannot be read | earlier rows are shown | they stay |
| GitHub cannot be reached | an earlier pull request is shown | it stays |
| a gateway's GitHub account changes: Settings connects or signs out, or a read is refused for want of a sign-in | pull requests of chats on that gateway are held | they go, and answers of reads begun before are dropped; chats on other gateways keep theirs |

## Rules

- **CHATCARD-001**: A chat's card shows only for the chat last pointed at: after 300 ms, or at once within 400 ms of another card. It stays while the pointer is on the chat, in the card, between them or on its way to the card, and goes 250 ms after the pointer left. With a keyboard, the chat a key moved to counts as pointed at, and one that focus was given back to does not. Escape, a scroll, a press and the chat going away close it, and a late timer changes nothing.
  Check: `src/desktop/model/hover-card.test.ts` (every reachable state), `src/desktop/chat-card/adapters/watch-chat-cards.test.ts` (what a pointer, a key, the focus and a scroll do).
- **CHATCARD-002**: An answer changes the card only when it belongs to the chat's newest read and to the GitHub sign-in, of the chat's gateway, it was asked under. A pull request is never shown beside a branch or repository it was not read for.
  Check: `src/desktop/chat-card/model/chat-facts.test.ts` (every reachable state).
- **CHATCARD-003**: Moving straight up or down a list shows each chat's card in turn, and the card is never in the pointer's way. In the sidebar, and in the separate chat list column, it lies beside the list, over no chat and none of a row's buttons. In the recent chats of a new tab, whose rows are as wide as the page, it lies to the side of the pointer. Where a narrow window leaves no such room beside a list, no card shows. It always lies inside the window. The Chats page shows no card.
  Required scenarios: chat-card-down-the-list, chat-card-down-the-list-webkit
  Check: `src/desktop/chat-card/model/chat-card-place.test.ts`
- **CHATCARD-004**: The card names the chat's repository and branch and the lines it changed; a chat in no git repository shows the files it made that the window knows of, or only its title and state (no card in a full list). Without the app mode feature `branch-names`, which Simple mode leaves out, the row says how many files changed and names no repository or branch. When the gateway could not list every change, the card gives no line counts and says "More than" the files it counted. Clicking the row opens the chat's changes.
  Required scenarios: chat-card-of-a-repository
  Check: `src/desktop/chat-card/model/card-rows.test.ts`
- **CHATCARD-005**: The pull request shown is the open one of the chat's branch, or the one touched last when none is open. Its row says what matters most now: draft, merged, closed, which check failed, checks running with how many are done, changes asked for, or ready to merge. It says ready only when GitHub says it could be merged now, which covers a review the repository requires, every check was read, and nobody asked for changes. Clicking the row opens it on GitHub.
  Check: `src/desktop/chat-card/model/card-rows.test.ts`, `spec_chatcard_005` in `crates/nessa-gateway-work/tests/github_methods.rs`
- **CHATCARD-006**: Without a GitHub sign-in, a chat in a GitHub repository shows one row that opens the accounts page in Settings, on the chat's own gateway. Where the gateway has no GitHub sign-in to offer, or this window may not read GitHub, no row shows.
  Required scenarios: chat-card-of-a-repository
  Check: `src/desktop/chat-card/model/card-rows.test.ts`
- **CHATCARD-007**: `changes.list` tells the chat's GitHub repository as `owner/name`: of the branch's remote, else of origin, else of the first remote on github.com, or null.
  Check: `crates/nessa-changes-git/tests/reader.rs`
- **CHATCARD-008**: Resting on a chat costs at most one read of its changes and one of its pull request, and none while the last read is fresh: 15 seconds while checks run, 60 seconds otherwise, and 5 seconds after a failed or signed-out read. Passing over chats without staying 150 ms on a card reads nothing. The window keeps what it read for 64 chats, the ones read last.
  Check: `src/desktop/chat-card/adapters/chat-facts-reads.test.ts`

## Plan

- [x] `changes.list` tells the GitHub repository.
- [x] `github.findPull` finds a branch's pull request with its checks.
- [x] One hover machine for browser tabs and chats.
- [x] The card, its facts and its place in `src/desktop/chat-card/`.
- [x] `eval` stories `chat-card-of-a-repository`, `chat-card-down-the-list` and `chat-card-down-the-list-webkit`.
