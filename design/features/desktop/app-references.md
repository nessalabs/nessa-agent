# A plugin's page points at something in Nessa

## User intent

A plugin should be able to take a person to what it made. An experiment has a
chat; its page should have a way there (Saurav, 2026-12-22: plugins are built
from primitives that compose).

Sources:

- [Plugins keep records, and agents in their chats write to them (#2472)](https://github.com/nessalabs/nessa-agent/issues/2472)
- [Plugins](../gateway/plugins.md) and [plugin pages in panes](app-panes.md)

## Decisions

- A reference is an object that says what kind of thing it names and carries
  that thing's id: `{kind: "chat", conversationId}`. A page can keep one in a
  record. Another kind is another value of `kind`, added when something needs it.
- Opening is the first thing a page may do with one. The page asks the window
  (`nessa/open`); the window opens the thing as it does from its own lists. No
  gateway call is made, since the person's window already holds the chat.
- A reference reaches only the app's own project. A chat elsewhere and a chat
  that does not exist get one answer, so a page learns nothing by asking.
- Only a page that has the keyboard may ask, by the same rule as the one key it
  hands the window ([APPPANE-003](app-panes.md)), so a page beside a chat cannot
  move the window while the person works elsewhere.
- A page that is left gives up the keyboard. It stays mounted, hidden, so its
  frame would otherwise go on hearing what the person types, and could go on
  asking.
- Rejected: a permission of its own. The app made the chat, and opening it shows
  the person their own chat and the app nothing.

## Requirements

- **APPREF-001**: A page that has the keyboard may send `nessa/open` with a
  reference. The window opens a chat in the app's own project and answers with
  an empty result: from the sidebar page in the focused pane, leaving the page;
  from a pane, beside it, as the window opens any chat beside another. Anything
  else opens nothing and is answered with a refusal: `not_focused`,
  `invalid_request` for what is not a reference, `not_found` for a chat outside
  the project or not listed, and `unavailable` while the window has not read its
  chats, or where nothing can be opened.
  Required scenarios: own-chat-opens, others-not-found, unknown-kind-refused, window-opens-own-chat, only-the-page-in-use, asked-before-the-list, page-opens-its-chat
- **APPREF-002**: A page over the content that is left while the keyboard is in it
  gives the keyboard to the chat in front. What the person types next reaches
  that chat and not the hidden page, and the page's next ask is `not_focused`.
  Required scenarios: left-page-gives-the-keyboard, hidden-page-may-not-ask, page-opens-its-chat

## Verification

- `src/desktop/installed-apps/model/reference.test.ts`,
  `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`,
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`,
  `src/desktop/workspace/ui/chrome/sidebar-view.test.tsx`.
- `verification/eval/desktop/stories/app-frame-open-chat.ts`.
