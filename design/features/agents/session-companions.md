# Something beside a chat

## User intent

Saurav, 2026-12-25: "whenever we have like a one view we want to focus on, like
with artifacts or outputs, or like the sim, or in future it can be anything else,
we should let plugins be able to attach to that surface as well, and like show up
as buttons in chat". And on 2026-12-26, about the simulator: "lets support this as
a native thing but still we can do the work so any plugin can get the same level
of access as well".

Issue: [#2978](https://github.com/nessalabs/nessa-agent/issues/2978).

## The pieces

| Piece | What it does alone |
|---|---|
| A companion | One view that stands beside one chat: whose view, what it is called, how it is doing now |
| A chat's button | What stands beside a chat is behind one button in its message box |
| The big view | Opens over the window with the chat at its side. It shows a companion as it shows an artifact |

A file on a message is an attachment, so this has another word.

## Decisions

- The gateway keeps companions in memory. Each says that something runs or is open
  now, and a gateway that starts again knows of nothing that is. Whoever put it
  there puts it there again. Rejected: saving them, which would show a button for
  a phone that is off. One is not kept there at all: a chat's
  [running services](../gateway/running-services.md) are known after a restart, so
  what stands beside the chat is made from them each time it is read.
- A chat's companions are part of its view, so every window that shows the chat
  hears of a change as it hears of a message. Rejected: a stream of their own.
- A plugin puts its own view beside a chat and never another plugin's or Nessa's.
  The gateway takes the plugin from its session, so there is no field to get wrong.
- Whether a plugin's companion still counts is asked each time the chat is read:
  the plugin is installed, declares the view for this place, and may change chats.
  Rejected: ending companions on each way a plugin can lose one of these, which
  misses the next way.
- A view says in the manifest that it can stand beside a chat, with the place
  `focus`. A person then opens it from the chat's button. A plugin never opens the
  big view by itself: it would cover what the person is doing.
- The page is told which chat it stands beside. That gives it no right to read the
  chat, which it asks for as any page does.
- One button however many there are. Rejected: a button each, in a row that scrolls,
  which pushed the model and access out of a narrow message box and showed two
  views of one plugin as the same icon.
- A companion belongs to the chat, not to a window. Closing the big view leaves it.

## State and order

A companion is set, set again, and gone. Setting, removing and deleting a chat take turns, so one
set last is never left on a chat that is gone.

| Order | Result |
|---|---|
| The same view set twice | One companion, with the newest title and status, in its first place |
| Removed, while it is being set | Gone: the one asked last is done last |
| Removed for what it showed (`at`), after another took its place | The other stays |
| Set, while the chat is being deleted | Refused, or gone with the chat |
| Set, then the plugin is removed or loses the right | The next read of the chat leaves it out, and open windows read again |
| The plugin gets the right again before anyone let go | It shows again |
| The person lets go, and the plugin sets it again | It is there again |
| The big view is open and its companion goes | The big view says so, and the chat stays at its side |
| What it shows (`at`) changes while the big view is open | The page is told, and is not loaded again |
| The person lets go, closes the big view and opens another before the answer | The other stays open |
| What the plugin holds can't be read just now | Its companion is left out until it can, and one more is refused `unavailable`. None loses its place |
| The chat is archived, and comes back | Its companions are still there |
| The chat moves to another machine | It has none there. A plugin on that machine puts its own beside it |
| The gateway starts again | No chat has a companion, but for the services that still stand |

## Requirements

- **COMPANION-001**: `sessions.setCompanion` puts a view of the calling plugin beside a chat, with a title and, if given, a status and what the page should show (`at`). It needs `sessions.change` for that chat. The view must be declared by the plugin for the place `focus`, else `not_supported`. Setting it again replaces its words and moves nothing. A person puts only Nessa's own views there, today `simulator` with the simulator's id as `at`; another view of Nessa's is `not_supported`, and a plugin can't put one of Nessa's there. Nobody sets or takes away `services`: it stands there while the chat has services, after all others.
  Required scenarios: set, set-again, undeclared-view, other-chat, person-sets-nessas, plugin-cannot-set-nessas
- **COMPANION-002**: `sessions.removeCompanion` takes one away, and answers whether there was one. A plugin takes away its own; a person takes away any in a chat they may change. With `at`, it is taken away only while it shows that.
  Required scenarios: plugin-removes-its-own, plugin-cannot-remove-anothers, person-lets-go, nothing-there, removed-while-set, only-what-is-named
- **COMPANION-003**: A chat's view lists its companions, the one set first first. A change is told to everyone who follows the chat. One whose plugin is not installed, no longer declares the view, or may not change that chat is left out, and followers hear that too. So is one set for a person whose chat it no longer is, unless the chat is the plugin's own. What needs waiting for, such as the installed plugins, is looked up first. Then whose chat it is, who may read it and what stands beside it are decided from one read of the chat, and so is setting one.
  Required scenarios: listed-in-order, followers-told, plugin-removed, right-turned-off, chat-given-to-another, chat-given-to-the-readers-team
- **COMPANION-004**: A chat has at most 8 companions. One more is refused `plugin_limit_reached` with nothing changed. Deleting a chat takes them along, also when one is being set at that moment. One that may no longer be shown gives its place to a new one. A chat's services come on top of the 8. The most there can be fit the chat's view: older turns give way.
  Required scenarios: ninth-refused, place-given-up, gone-with-the-chat, set-during-delete
- **COMPANION-005**: A manifest's view may name the place `focus` ([APPPANE-001](../desktop/app-panes.md)). A view that names only `focus` is not offered for a pane, a sidebar row or a tab.
  Required scenarios: focus-declared, focus-is-not-a-pane
- **COMPANION-006**: In the window, a companion of a chat is a button with an icon in its message box, named by its title and status. With more than one there is one button, and it lists them by title and status. The keys that move in that list do nothing outside it. Choosing one opens the big view with that companion and the chat at its side. The button goes when the companion does.
  Required scenarios: button-named, several-listed, keys-stay-in-the-list, opens-big, button-goes
- **COMPANION-007**: The page in the big view is told its `view`, the place `focus`, its `at`, and the `sessionId` it stands beside. When its companion goes while it is open, the big view says that it was closed and the chat stays. When only `at` changes, the page is told and keeps running. What the page asks to open comes to the front, and the big view closes.
  Required scenarios: page-told-its-chat, closed-while-open, opens-in-front, told-again-when-it-shows-another
- **COMPANION-008**: A plugin's page in a pane puts its view beside a chat, the person opens it from the chat's button, sees the status change, and lets go of it.
  Required scenarios: plugin-view-beside-a-chat

## Who owns what

| Fact | Owner |
|---|---|
| What stands beside a chat | `Companions` in `nessa-conversation`, in memory |
| Whether a chat has services, and how they are doing | `nessa-services`, asked when the chat is read |
| Which views a plugin has, and where they may show | the installed package |
| Whether a plugin may change a chat | Cedar, with the plugin's rights |
| Whose companion it may set or take away | Cedar, asked after it let the caller change the chat |
| Whether the big view is open, and on what | the window's `chatDetails` |

## Verification

- COMPANION-001, 002: `crates/nessa-gateway-sessions/tests/companions.rs`,
  `spec_companion_001_002_*` in `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`,
  `crates/nessa-conversation/tests/conversation/companion_calls.rs`; person-lets-go also in
  `src/desktop/workspace/ui/chat-views/chat-views.test.tsx`.
- COMPANION-003: `crates/nessa-conversation/tests/conversation/companion_calls.rs`,
  `spec_companion_003_*` in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` and
  `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`,
  `src/desktop/workspace/adapters/gateway/gateway-views.test.ts`.
- COMPANION-004: `crates/nessa-conversation/tests/conversation/companions.rs` and
  `companion_calls.rs` beside it.
- COMPANION-005: `spec_companion_005_*` in `crates/nessa-app-package/tests/static_package.rs`,
  `src/desktop/installed-apps/model/app-views.test.ts`.
- COMPANION-006, 007: `src/desktop/workspace/ui/chat-views/chat-views.test.tsx`,
  `src/desktop/installed-apps/ui/use-frame-bridge.test.tsx`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`.
- COMPANION-008: `verification/eval/desktop/stories/app-beside-a-chat.ts` in the real window.

## Plan

- [x] `keep` Companions of a chat, their limits, and what a read leaves out.
- [x] `calls` The two calls, and the companions in a chat's view.
- [x] `place` The place `focus` in a manifest.
- [x] `window` The button, the big view, and what the page is told.
- [x] `story` The evaluation story of COMPANION-008.

Setting and removing are O(8). A read asks once which views are
declared and once for the rights of each plugin that stands there, each of which
lists the installed plugins, and asks nothing when the chat has no companion.
