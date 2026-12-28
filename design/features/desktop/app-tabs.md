# An app opens only the tabs it is allowed to

## User intent

An app is a place with a home, the app itself, and tabs beside it, like a
project (Saurav, 2026-12-22: projects, the Library and apps are one
primitive). The app may ask for a tab: a web page, a chat of its own, or an
artifact in such a chat (Saurav, 2026-12-26: a plan an app writes is a document
among its artifacts, not a page of its own). It gets only what the person allowed when they set it up, and when it doesn't, the
person and the app are told why.

Sources:

- [One tab model](../issues/spaces.md) says what a place is and holds the tabs.
- [Plugins](../gateway/plugins.md) says how an app is set up, what it may be
  granted and how its page calls the gateway.
- [Plugin pages in panes](app-panes.md) says how an app's page is drawn.

## Decisions

- Cedar decides, through the policy every other app call meets. `window.openTab` is
  one more method of the app's own session. The window never decides that an
  app may open something; it opens only what an answer allowed.
- Asking for a tab changes nothing at the gateway, which only answers whether the
  app may. So an ask whose session closes before the answer is asked once more, on
  the session that comes next, and that session's answer decides. The page can't do
  this itself: its press is used up. A second loss is refused, so it ends.
- An app opens a tab only from a press: each press in its page lets it open one
  tab, and the press is used up by the asking. A page that opens tabs by itself
  is refused without asking the gateway, as a browser refuses a pop-up. A press
  not used within 30 seconds of the last one no longer counts. This is
  about the person's attention, not about permission, so the window owns it.
- A chat that is not in the app's project and one that doesn't exist get the
  same answer, so an app can't find out what else there is.
- An app can ask for a web page, a chat, an artifact, its own page once more, and
  what Nessa's own New tab offers: an empty browser, a terminal, its artifacts,
  its chats, or a new chat. Nothing else.
- An app may show its own New tab (Saurav, 2026-12-26: "we should let these apps
  or plugins define their own new tabs if they want"). It names one of its pages
  for the place `newTab` in its manifest, and + in the app's place then shows that
  page instead of Nessa's. Nessa's things are offered to it as kinds of tab, not
  as parts to draw, so the app decides what to offer and Nessa keeps each one the
  same everywhere. An app that names no such page keeps Nessa's New tab.
- What an app's New tab opens takes the New tab's place in the strip, as a choice
  in Nessa's own does. In a project, + always shows Nessa's New tab, since a
  project holds more than one app.
- A terminal is started by the window, as the person, in the app's own project.
  The app learns only that it opened. The list of its chats and a new chat need
  the right to change chats, as Nessa's list shows and starts them.
- Its own page once more is a tab too (Saurav, 2026-12-26: an experiment opens in
  its own tab, with no way back to draw). The app names what the page shows, `at`,
  in its own words, and Nessa hands that back to the page and reads nothing into
  it. There is one tab for each `at`, so asking again brings it forward and gives
  it the newest title. Such a tab is one more frame of the same app: it shares
  the app's session, and stays loaded behind the others while it is open.
- An app's page is a kind of tab, not of place (Saurav, 2026-12-26: "a project
  can add any new type of pages"). The person adds a pinned app's page to any
  project from its New tab. What that page asks for still opens in the app's own
  place, so an app's things stay in one place.
- An artifact is named with the chat that holds it, as `artifacts.create`
  answers both. The gateway decides by the chat's project alone. The window then
  reads the artifact through that chat, as the person, so naming a chat of the
  app's own with an artifact from elsewhere opens nothing. The tab is the one a
  project's artifact opens in; the app gets no second viewer.
- Only a web page, a chat and a terminal have a pane. Anything else asked for from
  a pane opens in the app's place, as a tab with no room beside does. A new chat
  takes the person there, since they are about to write in it.
- A permission changes only by ending the app's session, so what a place may
  open ends with the session that answered. Nothing compares versions or
  listings.
- A tab opened for an app comes to the front only while the app's page is what
  the person has in front of them. Otherwise it opens behind, and moves no
  focus.
- What an app's page in a pane opens goes in a pane beside it. When there is no
  room for one, or the project shows one of its chats at a time, it comes to the
  front of the app's place instead, and the project keeps its panes for when the
  person returns. Panes that belong to no tab have nowhere to be kept, so there
  it opens behind. Only a new chat, which the person asked to write in, leaves
  such panes, as going to any other place does.
- What an app's page in the big view beside a chat
  ([COMPANION-007](../agents/session-companions.md)) opens is treated like a pane's,
  but always comes to the front, also over panes that belong to no tab: the big
  view closes, so something has to take its place.
- What is already in a pane is brought forward there, not opened again.
- A chat has one tab in the window. Opening it for an app moves that tab to
  the app's place, unless the person is reading it: then it stays where it is.
  Opening it elsewhere moves it back. A project's main chat always stays in its
  project, so asking for it shows it there. The project made for the app shows
  only as the app, so a main chat there is one more chat in the app's place.
- In the place of an app that keeps chats the person has a New tab, as in a
  project ([SPACE-006](../issues/spaces.md)). What they open there is their own
  act, so the app's allowance does not cover it. In any other app's place there
  is no New tab, and it holds only what the app opened: a link opened there once
  the app may no longer open pages opens as a loose tab, and a tab the person
  parked there can still come back.
- Tabs are drawn only in the Issues layout. In the others an opening is
  refused, and the person is told where tabs show. For a page of its own the
  answer goes to the app alone, which can show that page where it is.
- A chat the app has just started may be allowed before the window has listed
  it. The opening waits up to ten seconds for it, for an artifact to be read
  and for a terminal to start, and stops waiting when the app's page goes or its session ends.
- An app's page is the first tab of its place and stays loaded behind the
  others, as a page the person left would be.

## State and order

One bridge drives one mounted page
(`src/desktop/installed-apps/model/frame-bridge.ts`), and it owns the wait for
the gateway's answer.

```mermaid
stateDiagram-v2
    [*] --> NoPress
    NoPress --> Pressed: the person presses in the page
    Pressed --> Asking: the page asks for a tab
    Pressed --> NoPress: 30 seconds pass
    NoPress --> NoPress: the page asks for a tab, refused
    Asking --> Asking: the session closed first, asked once more
    Asking --> Opened: the gateway says yes, and the page is still there
    Asking --> Told: the gateway says no, and the person is told why
    Asking --> Dropped: the page has gone, or gave the ask up before it was sent
    Opened --> [*]
    Told --> [*]
    Dropped --> [*]
```

| Order | Result |
| --- | --- |
| Press, ask, yes | the tab opens |
| Ask with no press, or a second ask on one press | refused, `app_tab_needs_press`, nothing sent |
| Press, 30 seconds, ask | refused, `app_tab_needs_press`, nothing sent |
| Press, ask, the page is replaced, yes | nothing opens |
| Press, ask, the page gives it up while the session opens | the ask is dropped; nothing opens and nobody is told |
| Yes to a chat the window hasn't listed, the page is replaced, the chat is listed | nothing opens |
| Press, ask, the permission is turned off before the answer | the app's session has ended, so the next one is asked: it says no, and nothing opens |
| Press, ask, the session closes, and the next one closes too | refused, `app_session_closed`; nothing opens |
| Press, ask, the session is taken by another window while the person is elsewhere | refused, `app_session_closed`; nothing opens |
| Yes, then the permission is turned off or the app is removed | the place forgets what it may open; tabs already open stay until closed, and an app that was removed loses its place |
| Yes to a chat the window hasn't listed | it opens once it is listed, or the person is told it hasn't loaded |
| Yes to an artifact its chat doesn't hold, or that can't be read in time | nothing opens, and the person is told it hasn't loaded |
| Yes to a terminal that can't start | nothing opens, and the person is told why |
| Yes to a terminal, then the New tab closes, the session ends or ten seconds pass before it starts | nothing opens, and the terminal is closed once it has started |
| Yes to one kind, then no to it later | the later answer wins |

## Requirements

- **APPTAB-001**: `window.openTab` runs only on an app's own session, and Cedar admits it only when the app holds the right `window.change` ([what a plugin may do](../gateway/plugin-rights.md)). A web page needs nothing more. A chat must be in the app's own project, and so must the chat an artifact is named with; the list of its chats and a new chat need the right `sessions.change`; one elsewhere and one that doesn't exist are both refused `plugin_tab_not_its_own`. Without the right every opening is refused `plugin_tabs_off`. A yes names every kind of tab the app may open at that moment, each decided by the same policy.
  Required scenarios: tab-allowed, tab-permission-off, tab-not-its-own, person-session-refused
- **APPTAB-002** [property]: In every state reached by presses, asks, answers in any order, the page being replaced and the session ending, a press going unused for its time, a tab opens only on the gateway's yes to that ask, at most once per ask, for the page that asked and is still there; there are never more asks than presses; and every refused ask of a page still there is answered to the page, with its reason.
  Required scenarios: opens-only-on-yes, one-ask-per-press, press-lapses, replaced-page-opens-nothing, refusal-names-why
- **APPTAB-003**: A refused opening the person pressed for shows them the app's name and the reason in words: tabs are off for this app and where to turn them on, it asked for something outside its project, Nessa couldn't check, or this window's layout has no tabs. A terminal that could not start says so in the words every terminal uses (APPTAB-007). An opening nobody pressed for shows nothing, and neither does a page of the app's own in a layout with no tabs: the app is told, and shows it in place.
  Required scenarios: person-told-why, unasked-is-quiet
- **APPTAB-004**: An allowed tab opens in the app's own place: beside the app's page, in front only while that page is in front, and an open one is brought forward and not opened twice. From a pane it opens in a pane beside the app's page where one fits, when it is a web page, a chat or a terminal; a new chat takes the person to the app's place, and a project keeps the page in its pane, while panes that belong to no tab close as they do whenever the person goes elsewhere. An artifact opens only when the chat it was named with holds it. A chat has one tab in the whole window. The app's page keeps running while another tab is in front. Asking for a new task there starts one on the list of all tasks.
  Required scenarios: opens-in-the-apps-place, page-keeps-running, artifact-of-its-own, opened-behind, beside-the-pane, one-tab-per-chat, main-chat-stays, new-task
- **APPTAB-006**: An app's page can be a tab. Asked for with `kind: "view"`, it opens beside the app's page with the title the app gave, one tab for each `at`, and that page is told its `at` with place `tab` in `nessa/app-context`. Opened by the person from a project's New tab, it is the app's page as in the sidebar, with no `at`, in that project. It is in front for APPTAB-004 while its own tab is. When the app is uninstalled, a tab of it left in a project says so.
  Required scenarios: own-page-once-more, page-in-a-project, page-told-what-it-shows
- **APPTAB-007**: An app whose manifest names a page for the place `newTab` shows that page when a New tab opens in its own place, and it is told place `newTab`. Any other app gets Nessa's New tab. What that page opens takes the New tab's place, except a new chat, which opens last as it does from Nessa's; one already open is brought forward and the New tab closes. An app can ask for `browser`, `terminal`, `artifacts`, `sessions` and `newSession` from any of its pages. A new chat starts only while the asking page is in front. A terminal that can't start opens nothing and the person is told why, in the words a terminal of their own fails with; one that starts after the wait has ended is closed.
  Required scenarios: own-new-tab, takes-its-place, new-chat-in-front-only, new-chat-from-a-pane, terminal-not-started, terminal-too-late
- **APPTAB-008** [property]: An ask that was out when the app's session closed or lost its connection is asked once more on the next session, and only the answer to that opens the tab. It is refused when that session closes too, when the app is gone, or when the session was taken from this window while nobody is at the window or the page is behind another. An answer to the first ask that comes late counts for nothing.
  Required scenarios: asked-once-more, second-loss-refused, page-behind-refused, late-answer-ignored
- **APPTAB-005** [property]: What a place may open is the last answer the app's open session got, also while that session reconnects. When the session ends or does not come back, as it does when the permission is turned off, the app is updated or it is uninstalled, the answer is forgotten. The place closes, with its tabs, when the app is uninstalled, or is unpinned and has no tabs.
  Required scenarios: permission-off-forgets, uninstall-closes-the-place, link-after-the-session

## Cost

Asking is one Cedar decision for the opening and one for each of the nine
kinds named in a yes, O(1), and at most one lookup of a chat's project. An
artifact is one more read by the window. The
page's asks count toward the bridge's existing bound of 16 calls at once. A
held press is one flag. The window keeps one list of at most nine kinds for an
app. Listing the apps in the sidebar is O(a + p) for a installed apps and p
places.

## Verification

- APPTAB-001: `spec_apptab_001_*` in `crates/nessa-gateway/tests/product/socket/installed_apps/admission/tabs.rs`
  and the row table in `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`,
  whose mutants each break a row.
- APPTAB-002, 005, 008: `src/desktop/installed-apps/model/app-tabs.test.ts` visits every
  reachable state of the bridge and catches broken versions of it;
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`,
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`.
- APPTAB-003: the words in `app-tabs.test.ts`; `verification/eval/desktop/stories/app-tabs.ts`.
- APPTAB-004, 005, 006, 007: `src/desktop/issues/adapters/store/app-tabs-commands.test.ts`,
  the app walk in `src/desktop/issues/adapters/store/places-spaces.test.ts`, and
  `verification/eval/desktop/stories/app-tabs.ts` in the real window.
