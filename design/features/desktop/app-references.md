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
  that thing's id: `{kind: "session", sessionId}`. A page can keep one in a
  record. Another kind is another value of `kind`, added when something needs it.
- Opening is the first thing a page may do with one. The page asks the window
  (`nessa/open`); the window asks the gateway on the app's own session
  (`window.show`), and once that is admitted opens the thing as it does from
  its own lists.
- Which chats an app may have opened is the gateway's to decide, as everything
  an app asks is: Cedar's `app_call.right` admits the call while the person
  leaves "Open chats and web pages in Nessa’s window" (`window.change`) on, and `sessions.get` says
  whether the chat is one the app may read. The window keeps no copy of that
  rule, so an app allowed to read all of a person's chats can have those opened
  too.
  A chat the app may not read and a chat that does not exist get one answer, so
  a page learns nothing by asking.
- Only a page that has the keyboard may ask, by the same rule as the one key it
  hands the window ([APPPANE-003](app-panes.md)), so a page beside a chat cannot
  move the window while the person works elsewhere.
- A page that is left gives up the keyboard. It stays mounted, hidden, so its
  frame would otherwise go on hearing what the person types, and could go on
  asking.
- The page must still have the keyboard when the gateway has answered. A person
  who went elsewhere while it was asked is not pulled back.
- Where it opens is the page's to say, in the words a view uses: `here`, in the
  page's place, or `beside`. Said nothing, a page opens as its place always
  has.
- A person who picks a page's command has just asked that page for something,
  as a press in it would. So the pick lets the page open one thing without the
  keyboard. It ends when they press or type anywhere, so a page that was slow
  never moves the window under someone who went on. Rejected: giving the page
  the keyboard on a pick, which would take what the person types next.
- Rejected: a permission of its own. `window.change` already says it.
- Rejected: the window comparing the chat's project with the app's. That is a
  second owner of what an app may reach.

## Requirements

- **APPREF-001**: A page that has the keyboard may send `nessa/open` with a reference. The gateway admits it for a chat the app may read while `window.change` is on (`window.show`, on the app's session), and then the window opens the chat and answers with an empty result: from the sidebar page in the focused pane, leaving the page; from a pane, beside it, as the window opens any chat beside another, unless the page says where (APPREF-003). Anything else opens nothing and is answered with a refusal: `not_focused`, also for a page that lost the keyboard while it was asked, `invalid_request` for what is not a reference, `not_allowed` with `window.change` off, `not_found` for a chat the app may not read, or that is gone or not listed here, and `unavailable` while the window has not read its chats, or where nothing can be opened. The ask is one of the page's calls, so it is also bounded and ended as they are: `too_many_requests`, `app_session_closed` and `app_unavailable` ([PLUGIN-003](../gateway/plugins.md)).
  Required scenarios: own-chat-opens, others-not-found, only-an-app-may-ask, unknown-kind-refused, window-opens-own-chat, only-the-page-in-use, gateway-admits-before-the-window-shows, asked-before-the-list, page-opens-its-chat
- **APPREF-002**: A page over the content that is left while the keyboard is in it gives the keyboard to the chat in front. What the person types next reaches that chat and not the hidden page, and the page's next ask is `not_focused`.
  Required scenarios: left-page-gives-the-keyboard, hidden-page-may-not-ask, page-opens-its-chat
- **APPREF-003**: `nessa/open` may carry `opens`. `here` shows the chat in the page's place: in its pane, which the page leaves, or over the sidebar page as before. `beside` opens it beside. Any other value is `invalid_request`. The gateway is asked about the reference alone. In a project's tab the chat stays in that tab beside what the tab shows.
  Required scenarios: says-where, other-place-refused, takes-the-pages-pane, here-in-a-project-tab
- **APPREF-004**: A page in a pane that was told of a picked command ([PLUGCMD-003](plugin-commands.md)) may send `nessa/open` without the keyboard until it has opened one thing, the person presses or types a key in the window or goes into an embedded page, even when they come back out of it, picks another command, or its pane closes. The menu it was picked from may give the keyboard back to the chat; the chat still opens where the page is. After that it is `not_focused` as any page is. The gateway's answer and every other refusal stay as APPREF-001 says, and a refusal does not use it up. An ask made under one pick is never answered under a later one.
  Required scenarios: pick-lets-its-page-open, newer-pick-stops-an-older-ask, one-pick-opens-once, acting-elsewhere-ends-it, takes-the-pages-pane

## Verification

- `spec_appref_001_*` in
  `crates/nessa-server/src/composition/references.rs` (over the real policy: its
  own chat seen; the person's chat and no chat both not found),
  `crates/nessa-gateway-desk/tests/references.rs` (each refusal, a person's session among them; what is not a
  reference refused) and
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/core.rs` and `crates/nessa-gateway/tests/product/socket/installed_apps/admission/rights.rs` (over an app's
  own session: `not_allowed` and journaled
  without `window.change`), and the `app-calls-its-right` rows of the app-call
  policy table in `nessa-auth`.
- `src/desktop/installed-apps/model/reference.test.ts`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`,
  `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`,
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`,
  `src/desktop/workspace/ui/chrome/sidebar-view.test.tsx`.
- `verification/eval/desktop/stories/app-frame-open-chat.ts`.
- APPREF-003: `src/desktop/widgets/app/model/open-ask.test.ts`,
  `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`,
  `src/desktop/issues/adapters/store/project-tabs-root.test.ts`,
  `verification/eval/desktop/stories/side-chat.ts`.
- APPREF-004: `src/desktop/installed-apps/adapters/picked-commands.test.ts`,
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`,
  `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`,
  `verification/eval/desktop/stories/side-chat.ts`.
