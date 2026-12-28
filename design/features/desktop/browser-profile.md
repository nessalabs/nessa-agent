# Kept browser profile

## User intent

The in-app browser keeps one sign-in for the desktop install. Parking a tab or
restarting the app does not drop it. A site may open a sign-in pop-up over the
tab that asked for it. Settings → Browser chooses the search engine and can
sign out of every site. A download asks where to save it.

## State

| State | Views | Pop-ups | Store | What Settings says |
| --- | --- | --- | --- | --- |
| Ready | 0 | 0 | the install profile | Kept on this computer |
| Browsing | one or more | 0 | the same profile | Kept on this computer |
| Sign-in pop-up | one or more | one or more, each owned by a view | the opener's profile | Kept on this computer |
| Parked | 0 (the view was dropped) | 0 (dropped with the owner) | the same profile, cookies kept | Kept on this computer |
| Signed out | 0 | 0 | wiped, then ready again | No sites signed in |
| macOS older than 14 | none opened | none | not the app webview | The in-app browser needs macOS 14 or newer. |

A view's identity stays the per-mount id the desktop already uses. That id is
not the data store. Every view in the install uses one store id,
`nessa.browser.p1`.

## Invariants

- The browser store is not the Nessa window's webview store. macOS 14 and
  newer pass that id to `with_data_store_identifier`. Windows uses one
  WebView2 environment and the `browser-profile` user-data folder. Linux uses
  one `WebContext` on that folder. `WebContext::new(None)` is the app's store
  and is never used.
- macOS older than 14 returns before a webview is built. Wry would otherwise
  use the app's default store when the identifier is omitted.
- A view is built with no URL. Navigation, download, and pop-up handlers are
  attached, then the view navigates. A browser page still receives no Nessa IPC.
- A pop-up is `NewWindowResponse::Create` with the opener's configuration
  (macOS), environment (Windows), or related view (Linux), so `window.opener`
  and the cookies are shared. It is a child of the desktop window, inset over
  the owning tab, in [a frame the window draws](browser-popup-window.md). Hiding the tab hides the pop-up. Closing or parking the tab
  drops it.
- Pop-up navigations and redirects use the same `website()` rule as a tab:
  http or https, a host, and no userinfo.
- A pop-up's navigation handler holds a weak link to the tab's sheet list.
  The list owns the pop-up view. A strong link there would keep the list, and
  the view, alive after the tab closed. Closing the tab releases every sheet
  before the tab view itself drops.
- Sign-out closes every view, which releases its sheets, before it wipes.
  `sign_out_allowed` refuses while any view or pop-up count is above zero.
  The store is removed only after that count is zero. Tabs then open again on
  the new empty store.
- Search URLs are built only in `browser-address.ts`, from the engine Settings
  stores. Google, Bing, and DuckDuckGo are built in. A custom template has
  exactly one `%s` and is an http(s) URL after that token is replaced.
- A download starts only when `website()` accepts the URL and the person
  chooses an absolute path. Cancelling the dialog cancels the download.

## Alternatives

- Incognito, or a new store id per mount, drops the sign-in when a tab parks.
  The mount id stays; the store id does not.
- The app's default website data store would share cookies with the Nessa
  window. A macOS older than 14 is refused instead of falling through to it.
- `NewWindowResponse::Allow` opens a separate system window. The pop-up is a
  sheet owned by the tab.
- Replacing wry's `WKUIDelegate` to observe `webView:didClose:` would also
  replace the file and media panels that delegate owns. Stock wry 0.55 stays.
- The Tauri save dialog hops to the main thread. The download callback is
  already on that thread, so the prompt is the platform dialog called there.
- A second signed-in counter would not be the cookie jar. Settings says the
  jar is kept, or that this process just wiped it. It does not invent a count.
- Network policy and agent browser access are not on this page. Those controls
  would not do anything yet.

## Pop-up self-close

`window.close()` on a pop-up is not delivered to the app by stock wry 0.55.

- macOS. `WryWebViewUIDelegate` implements `createWebViewWithConfiguration`
  and does not implement `webView:didClose:`. The fork seam is that method on
  the same delegate, plus a close handler on `WebViewBuilder`, removing the
  child view rather than the host window.
- Windows. `add_WindowCloseRequested` in wry's WebView2 binding destroys the
  webview window and takes no app callback. The fork seam is a close handler
  before that destroy, and it must not destroy the desktop window for a child.
- Linux. WebKitGTK emits `close`. The pop-up connects a second handler. A
  page-initiated close drops the wry handle. wry's own handler has already
  destroyed the widget, and `gtk_widget_destroy` returns when the widget is
  already in destruction, so the second destroy does not run dispose again.
  The handle is not leaked. An owner-initiated close suppresses that handler
  and drops the handle once.

Closing the owning tab still drops the pop-up on every platform, because the
app owns the view.

## Requirements

- **BPROFILE-001**: The desktop requires macOS 14.0, and an older Mac
  does not open the in-app browser.
  Check: `cargo test -p nessa-app --no-default-features open_browser`.
- **BPROFILE-002**: A sign-in cookie survives a new session on the same
  profile directory and survives closing the view.
  Check: `cargo test -p nessa-app --no-default-features sign_in_survives`.
- **BPROFILE-003**: A pop-up follows an allowed redirect, refuses a
  non-http redirect, closes on its own close, and closes when its owner closes.
  Check: `cargo test -p nessa-app --no-default-features sign_in_survives`
  and `sheet_owner_does_not_keep_the_tab_alive`.
- **BPROFILE-004**: Sign-out does not remove the cookie while a view is
  open, and removes it once every view is closed.
  Check: `cargo test -p nessa-app --no-default-features sign_in_survives`.
- **BPROFILE-005**: Settings → Browser offers Search with and Sign out
  of all, and does not offer network or agent controls.
  Check: `src/desktop/settings/ui/browser-settings.test.tsx` and
  `verification/eval/desktop/stories/browser-profile.ts`.
- **BPROFILE-006**: A download is saved only for an accepted http(s)
  URL and an absolute path the person chose.
  Check: `cargo test -p nessa-app --no-default-features download_prompt`.
