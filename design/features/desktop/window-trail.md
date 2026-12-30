# Back and forward in the window

## User intent

Saurav, 2026-12-30: "Please add back and forward navigation to Nessa itself,
like Claude's top-left controls. The website view has back and forward, but I
want Nessa to keep track of where I was in the app so I can go back to what I
was doing."

Two buttons beside the sidebar button go back to the last place in the window
and forward again.

Sources, each quoted where a rule below rests on it:

- [Issue 3275](https://github.com/nessalabs/nessa-agent/issues/3275): the
  request and its scope.
- [Go back and forward in the window](../../../docs/state/services/desktop/workspace/window-trail.md):
  the states and who owns each fact.

## Observations and assumptions

- A place is what the window has in front: every task, one task, the list of
  projects, a project's coordinator, one of its tabs, a chat or terminal, every
  agent, a widget opened over the window, or a page such as Devices or the
  Library.
- A project without a coordinator shows any of its chats on its first tab. Each
  of those chats is a place.
- A web page keeps its own history, with its own buttons. The page's tab is one
  place here, however far the person went inside it.
- Settings, Decisions, dialogs, menus, the peek over a list of chats and the
  right panel are not places. They close by themselves.
- Panes shown side by side are one step, and the step is the pane that was used
  last. Otherwise every click between two chats would have to be undone.
- The trail lives as long as the window's layout. A restart, or another layout in
  Settings, starts a new one. Assumption: nobody asked for it to survive a
  restart.
- A task, an app's pane or a widget that went away stays a step, because only its
  own view knows that it is gone. The view says so when the person returns.
- A general space belongs to no workspace, so its web pages stay steps in every
  one. Its chats and terminals belong to theirs.
- While a native web page has the keyboard, the keys go to that page, as they do
  for the window's other shortcuts. The buttons still work.

## Requirements

- **WINDOWTRAIL-001**: The trail writes down each place once it is in front, whatever brought it there. A new place drops what was ahead, a split is one step, and the newest hundred steps are held.
  Required scenarios: every-state, new-step-cuts-forward, nothing-in-front, bounded, places-in-order, every-agent, split-is-one-step, chat-outside-projects, widget-over-the-window, widget-over-a-home, split-at-home, home-without-a-coordinator, peeked-chat

- **WINDOWTRAIL-002**: Back and forward go to the nearest step that still exists and is not on screen already, and a button with no such step is disabled. A deleted chat, a new chat left empty, a closed web page, a project that went away and a chat of another workspace are passed over, and count again if they return. A chat drawn beside a page or in a list is on screen, so its own tab is passed over until that chat leaves the screen, and its step is kept.
  Required scenarios: every-state, returns, gone-is-skipped, deleted-chat, page-ahead-closed, another-workspace, app-taken-out, same-chat-in-its-own-tab, deleted-chat-at-home, same-chat-at-home, chat-beside-a-page, own-tab-beside-a-page

- **WINDOWTRAIL-003**: The trail always ends on what is really in front. A step that brought up something else becomes that place, and a step the window refused is dropped, so a button never sticks.
  Required scenarios: refused-step, two-moves-before-settling, closed-tab-lands-at-home

- **WINDOWTRAIL-004**: Going back shows the place as the person left it: a tab with its panes, the Tasks tab on the same task, a chat with its unsent words. A closed chat, terminal or list that still exists opens again, and a parked tab comes to the front where it is parked.
  Required scenarios: back-returns-to-the-chat, list-replaced-by-its-choice, closed-chat-tab, parked-tab, task-of-an-app-project, chat-of-a-closed-space

- **WINDOWTRAIL-005**: The buttons stand right after the sidebar button, at the same spot in every layout and over a page, and `⌘[` and `⌘]` do the same. While a dialog, Settings or Decisions covers the window, the keys move nothing behind it. Off the Mac, where a terminal reads `Ctrl+[` as Escape, a terminal with the caret keeps both keys.
  Required scenarios: buttons-and-keys, over-a-page, under-a-dialog, in-a-terminal

## Plan

- [x] `unit` `src/desktop/workspace/model/window-trail.test.ts` visits every
  state of a bounded trail and checks each rule there.
- [x] `unit` `src/desktop/workspace/ui/layouts/window-trail.test.tsx` and
  `src/desktop/issues/ui/window-trail.test.tsx` press the buttons and keys in a
  mounted window.
- [x] `eval` `verification/eval/issues/stories/back-returns-to-the-chat.ts` on a
  local world with the Chromium window and a mock agent.
- [x] `eval` `verification/eval/desktop/stories/library-artifacts-as-tabs.ts`
  presses the button over an artifact's tab.

## Verification

- `src/desktop/workspace/model/window-trail.test.ts`
- `src/desktop/workspace/ui/layouts/window-trail.test.tsx`
- `src/desktop/issues/ui/window-trail.test.tsx`
- `verification/eval/issues/stories/back-returns-to-the-chat.ts`
