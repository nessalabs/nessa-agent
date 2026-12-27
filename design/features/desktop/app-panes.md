# Plugin pages in panes, as the plugin declares them

## User intent

Plugins should shape Nessa to what a person wants without the person rearranging
much (Saurav, 2026-12-21). A plugin says in its manifest which pages it has and
where each belongs. A person opens one in a pane, beside a chat or alone, and
moves, resizes and closes it as any other pane.

Sources:

- [Plugin views and panes (#2454)](https://github.com/nessalabs/nessa-agent/issues/2454)
- [Mounted apps](mounted-apps.md)
- [Plugins](../gateway/plugins.md)

## Decisions

- `views` replaces `place`: one list answers what pages an app has, where each
  may be shown, and whether it opens here or beside. The app asks. The person
  decides: they turn the sidebar place off at setup, and move any pane.
- A manifest without `views` means one view, `main`, that a pane can show. An
  app that runs a program opens in a window of its own, so it has no views and
  declaring one is refused.
- At most one view asks for the sidebar, which has one row an app. When a person
  pins an app that asked for no sidebar place, its first view is the one shown.
- Every view is the same entrypoint. The page is told which view and place it
  is drawn in and draws itself for it. Rejected: one HTML file a view, which
  makes a package repeat its code for each page.
- Nessa draws the pane's header, so the app's name and the close button are
  never the page's to draw.
- One app's view shows in at most one pane, as a chat does. The sidebar page and
  a pane are different places and may both show.
- An app has no project of its own to be drawn in, so with a project in front
  a page always opens beside: it joins the tab's chat, or the coordinator when
  the tab shows none. Where there is no room beside, or no project in front, it
  shows outside the project's tabs.
- A plugin made before `views` said `place`. The gateway's store converts what
  is installed once: `sidebar` becomes one view, `main`, that both places can
  show, or an app too near the manifest size limit to name one keeps the single
  view a pane can show. Converting changes the package's digest, so a team approval of such a
  version is dropped and its install becomes a local one, each recorded.
- A page proves a press with a secret only Nessa's own script in the page
  holds, sent by a path the page cannot reach, so a page cannot claim one. The
  window keeps one record of what has the keyboard, shared by every page in it. Rejected: following the pointer, which the
  window does not see move from one page to another.
- An update never moves a page or pins one: the person did that.

## Requirements

- **APPPANE-001**: A manifest's `views` names one to four pages. Each has an `id` (`[a-z0-9][a-z0-9_-]*`, at most 32 bytes, unique in the app), a `title` (1 to 40 characters, no surrounding space, no control or invisible character), `places` (one or more of `sidebar`, `pane`, `newTab` and `focus` ([COMPANION-005](../agents/session-companions.md)), each once) and optionally `opens` (`here`, the default, or `beside`). At most one view lists `sidebar`, and at most one `newTab`, which needs a view that lists `sidebar` and an app that keeps chats, since no other app's place has a New tab ([APPTAB-007](app-tabs.md)). Anything else is refused as an invalid manifest before anything is recorded, and so are views on an app that runs a program. A manifest without `views` has one view, `main`, untitled, shown in a pane. The gateway names the views in the review and in the installed list, where an app whose setup has not finished has none yet.
  Required scenarios: views-named, views-refused, views-listed
- **APPPANE-002**: Every installed view that a pane can show can be found in the quick switcher by its title, or its app's name when it has none; like sessions, the best few matches are listed. A pinned app's sidebar row offers Open Beside when its view can show in a pane, and in the project view only while a project is in front. A view opens in the focused pane, or beside it when the person asked or the view `opens` beside and there is room. A view already in a pane is focused there and never drawn twice.
  Required scenarios: view-pane-key, view-opens-here, view-opens-beside, view-shown-once, view-in-switcher, view-in-project-tab
- **APPPANE-003**: The page keeps running, without a reload, while its pane is moved or resized and while other panes open and close. Pressing in the page focuses its pane. A page gets the keyboard only from a press in it or from Tab. One that takes it any other way loses it at once, back to what had it, though a key typed in that moment can be lost; the third time in a row Nessa stops the page and says so, with Reload. Closing the switcher returns the keyboard to the page, in the field it was in. The quick switcher's shortcut opens the switcher while a page has the keyboard, and the page does not hear it. The window's other shortcuts do not reach the window from inside a page.
  Required scenarios: page-kept-while-moved, press-focuses-pane, the-windows-key-leaves-the-page, typing-stays-in-the-chat, keyboard-taker-stopped
- **APPPANE-004**: When an app is removed while its page is in a pane, that pane says the app is no longer installed and closes as any pane does. When an update leaves the page out, the pane says the page is no longer in the app. Other panes stay as they were.
  Required scenarios: app-gone-in-pane
- **APPPANE-005**: A page that announces it is listening is told `nessa/app-context` with its `view` and `place`, its `at` in a tab the app asked for ([APPTAB-006](app-tabs.md)), its `at` and `sessionId` beside a chat ([COMPANION-007](../agents/session-companions.md)), and its `projectId` once the app has one, and is told again when the project changes.
  Required scenarios: page-told-view-and-place
- **APPPANE-006**: `read_window` names an app's pane by app and view. It says nothing of what the page shows.
  Required scenarios: window-names-app-view

## Verification

- APPPANE-001: `spec_apppane_001_*` in `crates/nessa-types/src/app_identity.rs`,
  `crates/nessa-types/src/hidden_text.rs`,
  `crates/nessa-app-package/tests/static_package.rs`,
  `crates/nessa-app-package/tests/installed_store.rs` and
  `crates/nessa-gateway/tests/product/socket/installed_apps.rs`.
- APPPANE-002: `src/desktop/workspace/model/pane-item.test.ts`,
  `src/desktop/workspace/application/usecases/panes.test.ts`,
  `src/desktop/workspace/model/session-search.test.ts`,
  `src/desktop/issues/adapters/store/project-tabs-root.test.ts`,
  `verification/eval/desktop/stories/app-pane.ts`.
- APPPANE-003: `verification/eval/desktop/stories/app-pane.ts`,
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`,
  `src/desktop/widgets/app/adapters/dom/frame-focus.test.ts`.
- APPPANE-004: `src/desktop/installed-apps/ui/mounted-app-page.test.tsx`,
  `verification/eval/desktop/stories/app-pane.ts`.
- APPPANE-005: `src/desktop/installed-apps/model/frame-bridge.test.ts`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`.
- APPPANE-006: `spec_apppane_006_*` in
  `crates/nessa-conversation/src/mcp_servers/conversation_tools.rs` and
  `crates/nessa-gateway-desk/tests/window_methods.rs`,
  `src/desktop/workspace/application/usecases/window.test.ts`.
