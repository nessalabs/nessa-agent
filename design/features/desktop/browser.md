# In-app browser

## User intent

The desktop browser keeps one sign-in per install, opens SSO pop-ups as sheets
the tab owns, and can be used like a normal browser. An agent reads and, later,
acts on a page only through the conversation's own tools, with a grant that is
checked again at send time and an effect that runs on the document the person
approved. An org can set the allowlist, the proxy and the extra certificates,
and the person sees that policy as read-only.

The current browser tab is
[Browser tab in the right panel](browser-tab.md), and the trackpad gesture over
a page is [Swipe to go back and forward](browser-swipe.md). This feature is the kept
profile, the everyday browser, the enterprise policy and the agent bridge on
that surface.

Sources this file rests on:

- [Keep one browser profile across views](../../../docs/state/services/desktop/workspace/browser-profile.md)
- [Restore tabs, list a download, and remember a site's answer](../../../docs/state/services/desktop/workspace/browser-everyday.md)
- [Grant an agent the use of a page](../../../docs/state/services/desktop/workspace/browser-bridge-grant.md)
- [Run a browser effect on the approved document](../../../docs/state/services/desktop/workspace/browser-bridge-effect.md)

## Observations and assumptions

- One persistent store per desktop install, kept apart from the app's own web
  view. macOS 14 and newer uses `with_data_store_identifier`. Below 14 the
  browser refuses to open, because wry would share the app's store. Windows
  uses its own WebView2 environment. Linux uses its own `WebContext`.
- A view is built with no URL. Its rules are installed, then it loads. wry
  cannot pause a view's network in place, so a smaller allowlist or a new
  proxy or CA closes every view in the same main-thread turn, applies the
  change with no view open, and reopens on the same store.
- SignInKept holds in the model because only Sign out of all sites writes the
  sign-in. The per-OS restart, park and network tests are the evidence that
  the sign-in survives.
- Pop-ups use `NewWindowResponse::Create` and show over their tab in [a frame of their own](browser-popup-window.md). Their redirects
  use the same rules as the tab. A pop-up closes with its tab, and with
  `window.close()` through the pinned wry close hook.
- WebRTC and some service-worker fetches skip the navigation rules. The proxy
  is the backstop.
- The agent bridge is the conversation MCP tools `browser_tabs`,
  `browser_read` and `browser_screenshot`, and later `browser_navigate` and
  `browser_act`. Every tool follows the chat's access level: Ask shows the
  card, Auto skips it for reading and opening a page, Full access skips it.
  The navigate card shows the destination URL.
- Settings › Browser is short: Search with (Google, Bing, DuckDuckGo, or a
  custom URL containing `%s`), then Sign-ins, Network, and Agents (Off, This
  computer, Any gateway). While an agent uses a tab, the tab takes a light
  accent tint and its favicon a soft accent ring.
- The passkey entitlement lives in a separate entitlements file added only by
  official signing. The app checks at runtime whether it holds it, and
  otherwise tells the site's passkey ask that it is not available in this
  build. The decision and the toolbar sentence are in
  [Browser enterprise auth](browser-enterprise-auth.md).
- The host-pattern matcher, the `site` attribute and the `forbid` on
  `rule.grant`, and the wry patches (authentication challenge, pop-up close,
  Windows `FrameNavigationStarting`, isolated content worlds) are later
  changes named in the plan below.

## Requirements

- **BROWSER-001** [model]: A view never fetches a host outside the allowlist, and never fetches through a network setup the policy has already replaced.
  Model rules: desktop-workspace-browser-profile#FetchesSafe
- **BROWSER-002** [model]: A live tab and its pop-up are on hosts the allowlist still permits, including a pop-up redirect.
  Model rules: desktop-workspace-browser-profile#AllowedOnly
- **BROWSER-003** [model]: An open view runs on the network setup applied to the store. A proxy or CA change is applied with no view open.
  Model rules: desktop-workspace-browser-profile#FreshNetwork
- **BROWSER-004** [model]: A pop-up exists only while the tab that opened it is live, and parking or closing that tab closes the pop-up.
  Model rules: desktop-workspace-browser-profile#PopupOwned
- **BROWSER-005** [model]: Sign out of all sites wipes the store only after every view on it has closed.
  Model rules: desktop-workspace-browser-profile#WipeAlone
- **BROWSER-006** [model]: In the model, only Sign out of all sites clears the sign-in. The model holds this because only that step writes the sign-in. The per-OS tests are the evidence that a restart, a park and a network change keep it.
  Model rules: desktop-workspace-browser-profile#SignInKept
- **BROWSER-007**: The address field and the new tab search with the engine the person picked (Google, Bing, DuckDuckGo, or a custom URL containing `%s`).
  Required scenarios: address-field-searches-chosen-engine
- **BROWSER-008** [model]: After a restart, each tab shows the back and forward stack it had, including the entry it was on.
  Model rules: desktop-workspace-browser-everyday#HistoryRestored
- **BROWSER-009** [model]: A finished download appears once in the downloads list. A failed download does not appear there as saved.
  Model rules: desktop-workspace-browser-everyday#DownloadListed
- **BROWSER-010** [model]: A permission answer is stored for the site that was asked. The model records one answer per site. Camera, microphone, location, notifications and clipboard are the prompts the later scenario checks.
  Model rules: desktop-workspace-browser-everyday#AnswerIsPerSite
- **BROWSER-011** [model]: A site that has been allowed or denied keeps that answer, and the prompt does not return for it.
  Model rules: desktop-workspace-browser-everyday#PromptRemembered
- **BROWSER-012**: Command-click and `target=_blank` open a new tab, except that a plain click on a link to another site opens the [link pop-up](link-preview.md). The context menu can open a link in a new tab, copy a link, and save an image. A site can be pinned to the project. The person can choose a file to upload. Find, per-site zoom, print and full screen video work in the tab. Nessa can be registered for http and https so an outside link opens in a tab.
  Required scenarios: cmd-click-opens-tab, context-menu-opens-tab, context-menu-copies-link, context-menu-saves-image, pin-site-to-project, file-upload-picker, find-in-page, per-site-zoom, print-page, fullscreen-video, default-browser-opens-link
- **BROWSER-013**: On a build that holds the passkey entitlement, the site's WebAuthn request reaches the platform. On a build that does not, the app tells the site it is not available in this build and offers to open the page in the system browser. The entitlement file is added only by official signing.
  Required scenarios: passkey-unavailable-fallback
- **BROWSER-014**: A client certificate and an extra CA from the browser policy are used for the site that asks, and a custom CA in the stack is trusted for that site.
  Required scenarios: mtls-custom-ca
- **BROWSER-015**: When the org sets the allowlist, the proxy or the certificates, Settings shows them read-only with a Managed by tag. Shrinking the allowlist closes every view and reopens them on the new rules. A proxy change keeps the sign-in.
  Required scenarios: shrink-closes-and-proxy-keeps-signin
- **BROWSER-016** [model]: Navigate and act follow the chat's access level. In Ask both are asked, in Auto opening a page is not, and below Full access `browser_act` is asked unless the person remembered `browser_act` on that site. A remembered rule covers one tool on one site.
  Model rules: desktop-workspace-browser-bridge-grant#ActsAskBelowFull, desktop-workspace-browser-bridge-grant#AskAlwaysAsks
- **BROWSER-017** [model]: A remembered allow covers one site. A rule that would cover every site fails that check. A rule that no longer stands is not used when the gateway sends. A rule with no site is refused by the later `forbid` on `rule.grant`. The model has no site-less rule.
  Model rules: desktop-workspace-browser-bridge-grant#RulesScopedToKindAndSite
- **BROWSER-018** [model]: The grant keeps the policy revision from the decision. A site removed while the card is open is refused at send time, and the host refuses a grant whose revision it has not applied.
  Model rules: desktop-workspace-browser-bridge-grant#HostFollowsPolicy
- **BROWSER-019** [model]: A call that skipped the card because of the chat's access level is sent only while the access level, read again just before the send, still skips that tool.
  Model rules: desktop-workspace-browser-bridge-grant#AskAlwaysAsks, desktop-workspace-browser-bridge-grant#ActsAskBelowFull
- **BROWSER-020**: On a local gateway, a read of a typical page answers in under 300 ms. The read is text plus a numbered element list. A screenshot is taken only when the agent asks for one.
  Required scenarios: local-read-under-300ms
- **BROWSER-021** [model]: An effect runs on the document the grant was approved for. The page checks the document token in the same task that acts.
  Model rules: desktop-workspace-browser-bridge-effect#EffectOnApprovedDoc
- **BROWSER-022** [model]: A request whose effect landed is never reported as refused. A lost answer is reported as unconfirmed, it may have happened. A resend returns the stored answer.
  Model rules: desktop-workspace-browser-bridge-effect#NoFalseRefusal
- **BROWSER-023** [model]: The gateway reports ok only for the answer that carries the request id it is waiting on.
  Model rules: desktop-workspace-browser-bridge-effect#OkIsItsOwn
- **BROWSER-024** [model]: After the agent is told unconfirmed, the host does not run that command. The request says how long it may take to start, counted from its arrival at the desktop, and that time is shorter than the agent's wait. The desktop drops a request whose time has passed or whose sender had already hung up when it arrived, and the page starts no step after it.
  Model rules: desktop-workspace-browser-bridge-effect#NoRunAfterGiveUp
  Required scenarios: every-request-carries-how-long-it-may-wait, a-request-whose-time-has-passed-is-not-run, a-request-whose-sender-hung-up-is-not-started, the-page-is-given-only-the-time-that-is-left, a-busy-page-runs-no-step-once-the-time-has-passed
- **BROWSER-025**: A download the page starts is offered to the person. macOS does not cancel it. Windows does not show Edge's own download UI.
  Required scenarios: download-prompt
- **BROWSER-026**: The address field can search the history of pages this profile has opened.
  Required scenarios: address-field-searches-history
- **BROWSER-027**: Kerberos is checked on macOS. On Windows, WebView2's `AuthServerAllowlist` is set from the browser policy.
  Required scenarios: kerberos-from-policy
- **BROWSER-028**: The window publication gains browser tabs as title and site only. `browser_tabs` does not include the URL query or fragment.
  Required scenarios: published-tabs-are-title-and-site
- **BROWSER-029**: Cedar `browser.use` is granted only for the person's own chats. The org can turn it off, and the site must be allowed. This check is not in the grant model.
  Required scenarios: browser-use-own-chats
- **BROWSER-030**: Every browser request is audited, with the request, the site, and the outcome.
  Required scenarios: browser-request-audited
- **BROWSER-031**: A browser tool result never includes cookies, storage, headers, or credentials.
  Required scenarios: read-omits-credentials
- **BROWSER-032**: While an agent uses a tab, the tab takes a light accent tint and its favicon a soft accent ring.
  Required scenarios: agent-tab-accent
- **BROWSER-033**: The agent can open, switch, and close tabs, follow a pop-up sign-in, upload a chat file into a page, and hand a download back to the chat. A page alert or confirm is shown to the person.
  Required scenarios: agent-opens-tab, agent-follows-popup, agent-uploads-chat-file, download-handed-to-chat, page-dialog-shown-to-person
- **BROWSER-034**: A WebRTC or service-worker fetch that skips the navigation rules still goes through the proxy.
  Required scenarios: webrtc-uses-proxy
- **BROWSER-035**: In a project tab that shows a page, the Private button opens a new private tab and leaves the page as it is. On a tab with no page yet it turns that tab private in place, and the project tab shows purple while it is private.
  Required scenarios: private-button-new-tab
- **BROWSER-036**: The browser toolbar ends in More. More holds Reload, Forward, Zoom (out, actual size, in), Print, Downloads, Private browsing, History, Clear browsing data, Open in default browser and Browser settings. Downloads is a large sheet, with an empty state when nothing was saved. History opens as one project tab: the profile's visits by day, newest first, searchable, each removable, each opening its page in a new tab. Clear browsing data clears history, or cookies, cache and sign-ins with the same wipe as Sign out of all. Browser settings opens Settings › Browser, and ⌘, closes Settings again onto the tab it was opened from. A private tab's visits never reach History.
  Required scenarios: more-menu-history-and-clear
- **BROWSER-037**: A browser ask is a card in its chat that says, in the page's words, what the agent wants: "Codex wants to read wiki.test", a tab list, an address, or the steps it will take, the most serious one in the head. When the steps are listed under the head, a form's head is "fill in a form" and its click or key press is a step of its own right below; where they are not listed, as in the bar above the tab, the head names the click or key press. The card is worded from the typed ask the gateway checked, never from the tool's arguments, and its tab rows are the gateway's own listing of the tabs the agent would see. Its answers are Deny, Allow once and, where a rule can be saved, "Always allow on <site>" naming the same site the rule saves. The longest act a tool accepts, and a tab list's rows (kept within a byte budget and dropped further until the whole review fits, the rest counted), still fit under the gateway's cap on open reviews; an address to open is held to the same 2048-byte bound the ask publishes.
  Required scenarios: a-card-shows-what-is-asked-and-what-always-saves, the-longest-act-still-fits-on-a-card, a-tab-card-of-long-titles-and-hosts-stays-in-its-byte-budget, a-navigate-address-stays-within-the-published-url-bound, a-tab-card-drops-rows-until-the-whole-review-fits, card-words-per-tool, act-names-most-serious-step
- **BROWSER-038**: Once answered, the card folds to one line under the agent's steps ("You allowed Codex to use expenses.test once", "from now on", "You didn’t let Codex read wiki.test", "ended unanswered"), read only from the tool's result, so an answer given anywhere folds the same way. Each call keeps one record of how its card was answered, and every result reads it, a failed one too, so a call that fails after the answer still folds and still names the site it was about. "From now on" is said only when the site rule was saved; an always answer whose rule was not kept folds as once. While an act or open is waiting, a slim bar above the agent's own tab says the same head with the same answers; answering the bar or the card answers both, and neither takes focus or waits before it can be pressed.
  Required scenarios: folded-from-result, bar-answers-the-card, an-answer-after-the-deadline-folds-as-ended, an-always-allow-that-was-not-kept-folds-as-once, a-failure-after-the-answer-keeps-the-answer
- **BROWSER-039**: Card rows name each element by what the page calls it (visible text, then its label, then aria-label, placeholder, name), with a warning where the visible text and the label differ or the element is hidden. The host keeps what each card was first shown for that act request, answers every later describe of it with the same,  and the act refuses with element_changed before any step if an element no longer matches or is another node at the same number. Describing never binds a document token, needs the document the card is about, and its answer is clipped.
  Required scenarios: a-conflicting-html-label-or-aria-label-warns, a-print-names-the-node-itself, a-transparent-ancestor-hides-the-element, describe-needs-the-document-and-never-binds-one, an-act-checks-the-shown-elements-before-any-step, an-answer-is-read-and-clipped, the-act-the-card-was-about-checks-what-the-card-showed, steps-use-page-names

- **BROWSER-040**: On macOS a page in the browser view records with the microphone or the camera only when the person has allowed that site to. The answer is read natively each time the web engine asks, for tabs, the link pop-up and site pop-ups alike. It is the answer for the site of the frame that asks, so a frame from another site needs its own, and a request for both devices needs both. A site with no answer is refused. The page's own call raises the question first, and only the host can answer it.
  Required scenarios: a-site-records-only-what-the-person-allowed-it, a-frame-answers-for-its-own-site, tabs-and-popups-are-built-with-the-rule, asks-first, page-cannot-answer, asked-is-recorded, watch

- **BROWSER-041**: In Clear browsing data, the row under the pointer or the keyboard is tinted as one shape: the same corners on all four sides and the same room before its checkbox as after its text, with the checkboxes in line with the title (Saurav, 2026-12-29: "see how on hover how those rows are not good").
  Required scenarios: clear-browsing-rows-are-even-chromium, clear-browsing-rows-are-even-webkit
  Tier: full

- **BROWSER-042**: A request for the browser wakes the main thread once it is in the queue, whichever thread sent it. On macOS a page's right-click menu opens after the event that asked for it, so requests are still answered while the menu is open. Only the newest menu asked for opens, and none opens over another. On Linux and Windows an open menu, and on Linux an open save dialog, still holds requests back; BROWSER-024 then drops the late ones.
  Required scenarios: each-request-wakes-the-main-thread-once-it-is-waiting, only-the-newest-menu-opens-and-one-at-a-time
- **BROWSER-043**: Each Nessa on one computer has its own browser socket and token, named from its gateway's data folder, however long that folder's path is. An agent reaches only the browser of the Nessa it runs in, and closing another Nessa changes nothing for it.
  Required scenarios: each-data-folder-has-its-own-socket-and-token, a-long-data-folder-still-has-a-socket, a-link-in-place-of-the-sockets-folder-is-refused
- **BROWSER-044**: A browser history file that is not JSON, or has a section of the wrong kind, is kept beside the new one as `everyday.unread.json`, the newest one only, and the log says so. What could be read of it is carried over. A file that cannot be opened is left as it is and nothing is saved over it until Nessa opens again. Clearing history and signing out of all sites remove the kept file and a file that could not be opened too, and say so when some history could not be removed.
  Required scenarios: a-damaged-file-is-kept-aside-and-a-new-one-is-started, a-section-of-the-wrong-kind-is-kept-and-the-rest-is-read, a-file-that-cannot-be-opened-is-left-alone, clearing-history-and-signing-out-remove-the-file-kept-aside, history-that-could-not-be-removed-is-not-called-cleared
- **BROWSER-045**: On macOS only the web view on top under the mouse sets the pointer, so a page shows its own hand, text bar and resize arrows, and Nessa's window shows its own again once no page covers it. WebKit before version 7625 lets every web view under the mouse set the pointer, whichever one is on top.
  Required scenarios: a-page-over-the-window-shows-its-own-pointer, the-window-has-its-pointer-back-when-the-page-is-hidden

## Everyday browsing

The contracts crate owns the history stack, the saved-download record, the
permission answer, and the search template. The preview pane owns the file
those records are kept in, next to the browser profile. A private tab is a
wry incognito view, and so is a popup it opens. Its history and permission
answers stay in memory and are dropped with the last private tab. They are
never written. Turning private off closes that page and does not open it in
the normal view. Open link in new tab from a private page opens another
private tab.

The saved list is the registry's saved rows. A download that is still saving,
failed, or canceled is shown in the panel and is not a saved row. The first
record for an id stands. A permission is one answer per origin and prompt.
No answer means ask. Reset removes the answer, so the site is asked again.
The profile's history is one journal (`everyday/journal.rs`): every page
it opened, with the time it was opened, the newest 2,000 kept. The address
field searches it, and the History tab lists it by day in pages of 200,
searches it, removes one visit, or clears it. A private tab writes to a
journal of its own that is held in memory only. Search URLs are still
built only in `browser-address.ts`, from the engine Settings stores. The
query is encoded the same way as `SearchEngine` in the contracts crate.

The context menu is a native menu on the page and the toolbar. It does not
register Nessa for `http` or `https`. The child page can post a permission
ask or a context target on its own channel. That channel is not the desktop
command bridge: the host reads the origin from the page address and ignores
every other message. The post is kept only when it carries the channel the
main frame was given, and a request id that is already waiting is not settled
for a different prompt.

Two layers hold a permission answer. The page script (`browser-page.js`)
raises the question: it replaces the functions a page asks through on their
prototypes, and settles a wait only for the host, which holds a secret made
for that view and never sent through the page. For the microphone and the
camera on macOS the host decides again underneath
(`preview_pane/capture.rs`, on the wry fork's `with_media_capture_handler`),
from the stored answers alone. Location, notifications and the clipboard have
no such second layer: for them Nessa's question is as strong as the script,
which runs in the main frame of a tab or link pop-up, and in a frame or a
site pop-up the web engine's own handling is what applies. On Windows and
Linux the same is true of the microphone and the camera. Nessa's question is
answered in a tab or the link pop-up; a frame or a site pop-up records only
for a site already allowed there. Resetting a site's answers applies to its next
request; the web engine may not ask again for a page it already let record
until that page is left. On macOS WebKit hands a site pop-up its opener's
configuration, scripts included. `preview_pane/popup.rs` gives the pop-up a
script controller of its own, because in a shared one the opener's script would
ask in the pop-up and be answered in the opener, and closing the pop-up would
take the opener's message handler with it. Nessa's own windows are not browser views and keep
the microphone for Talk.

The state chart still checks one saved download, one answer per site, and a
restored stack. Saving, failure, cancel, search, and the menu sit outside
that chart, as that page already says.

## Plan

- [x] `model` `BrowserProfile.tla` and `scripts/state-docs/probes/browser-profile.mjs` (BROWSER-001 through BROWSER-006).
- [x] `model` `BrowserEveryday.tla` and `scripts/state-docs/probes/browser-everyday.mjs` (BROWSER-008 through BROWSER-011).
- [x] `model` `BrowserBridgeGrant.tla` and `scripts/state-docs/probes/browser-bridge-grant.mjs` (BROWSER-016 through BROWSER-019).
- [x] `model` `BrowserBridgeEffect.tla` and `scripts/state-docs/probes/browser-bridge-effect.mjs` (BROWSER-021 through BROWSER-024).
- [ ] `unit` A small host-pattern matcher crate that the browser policy and egress can both adopt.
- [ ] `unit` A `site` attribute on the permission-rule row, and a `forbid` on `rule.grant` in `rules.cedar` that refuses a `browser_*` rule with no site and any remembered rule for navigate or act. The site is in the evaluator context.
- [ ] `unit` wry patches, sent upstream and pinned on a fork: authentication challenge, pop-up close on three operating systems, Windows `FrameNavigationStarting`, and isolated content worlds.
- [ ] `eval` P1 scenarios: a cookie survives restart and park, the address field searches the chosen engine, a pop-up redirects and closes with `window.close()` and with its tab, and `download-prompt`.
- [x] `unit` The preview pane's everyday stores: a saved download is listed once, a failure is not saved, a permission is per origin and resets to ask, a private tab writes neither history nor permissions, history keeps the newest 2,000 visits with their times, lists them newest first in pages, forgets one, and clears, and a context target becomes the menu lines.
- [x] `unit` Which site may record, the page script's questions, and that tabs and pop-ups are built with the rule (BROWSER-040). Not yet run against WebKit on a Mac.
- [ ] `eval` P1b scenarios named on BROWSER-012 and BROWSER-026, plus a download in the list and a remembered permission answer.
- [ ] `eval` P2 scenarios named on BROWSER-013, BROWSER-014, and BROWSER-027. The decision and toolbar sentence are specified in [Browser enterprise auth](browser-enterprise-auth.md).
- [ ] `eval` P3 scenario `shrink-closes-and-proxy-keeps-signin`, and `webrtc-uses-proxy`.
- [ ] `eval` P4: a mock agent reads a fake SSO page after approval, a navigation in between refuses, a site removed while the card is open refuses, a lost answer is unconfirmed, `local-read-under-300ms`, `published-tabs-are-title-and-site`, `browser-use-own-chats`, `browser-request-audited`, `read-omits-credentials`, and `agent-tab-accent`.
- [x] `unit` `browser_navigate` and `browser_act` ask every time, then admission and settle (BROWSER-016, BROWSER-021 through BROWSER-024). A passed deadline is unconfirmed before a bad document token. The active tab is BROWSER-032.
- [x] `unit` A late request, the time the page is given, waking the main thread, the socket's place and the damaged history file (BROWSER-024, BROWSER-042 through BROWSER-044). `src-tauri/tests/main_thread.rs` opens a real menu in a real event loop on macOS.
- [x] `unit` The pointer over a page (BROWSER-045). `src-tauri/tests/page_pointer.rs` lays one real web view over another, moves the real mouse, and reads the pointer macOS shows. It runs on GitHub's Macs only, because it takes the mouse.
- [x] `unit` Browser cards in chat, the folded line and the bar on the agent's tab (BROWSER-037 through BROWSER-039).
- [ ] `eval` P5: a mock agent acts after approval, a resend does not act twice, and the scenarios named on BROWSER-033.

## Adversarial review

Rounds 1 and 2 reviewed the plan and the three copied models, and their
fixes are already in those files. A later pass by the author of these pages
recorded the model limits below. A separate reviewer then read the same diff
and tried to break the models, the rules, and the probe wiring. The models
held. The missing rules that reviewer named are BROWSER-025 through
BROWSER-034, the file-picker and context-menu scenarios on BROWSER-012, and
the split in BROWSER-017 between the model and the later `forbid`.

- SignInKept holds because only `Wipe` writes `signedIn`. The control
  "network change recreates the store" clears that flag on `ApplyNetwork`. It
  does not construct a second store. BROWSER-006 says so, and points at the
  later per-OS tests.
- Two profile controls weaken a second guard, because the state they name is
  otherwise unreachable. "network applied with views open" also drops the
  close on the network change. "wipe with views open" also drops the close on
  Sign out. Both match the verified controls. The pages name the second guard.
- "shrink keeps views open" and "open loads before installing rules" each
  break AllowedOnly and FetchesSafe. "network applied with views open" breaks
  FetchesSafe and FreshNetwork. "answer taken without its id" breaks
  OkIsItsOwn and NoFalseRefusal. Each probe names every rule that breaks.
- "a resent request runs again" breaks NoFalseRefusal. The second run is
  reported as refused. It does not break NoRunAfterGiveUp.
- Five grant controls grow past the catalog cap of 2000 states once the
  broken rule is removed: always-allow 2878, Full access covers actions 3398,
  send skips the rule recheck 2894, send skips the revision recheck 2112, and
  send skips the access-mode recheck 2882. The checker would leave the
  remaining rules unchecked. Those probes keep the verified guard change and
  also keep the request on site `a`, which the model treats as symmetric with
  `b`. The named rule still breaks, and the confirming runs are 1380, 1640,
  1388, 779 and 1382 states. The whole-tool control and the approval-restamp
  control still range over both sites (1896 and 1948). The three model files
  are the verified copies, unchanged.
- BrowserEveryday does not interleave its three owners. Each of its six
  controls breaks exactly one rule, and the confirming run stays near 235
  states. The stacks are lengths and cursors, not URLs.
- The effect model's single `Run` step is the design. wry still evaluates
  scripts in the page's own world, and WebView2 has no content worlds. The
  isolated world is a patch listed in the plan, not something the model proves.
- The models leave out frames and iframes, the published tab copy, two agents
  on one tab, and Cedar `browser.use`. A document changes at most once, policy
  revisions are 0 and 1, and there are two request ids. Deadlines are a timing
  assumption.

## Verification

- `docs/state/tla/services/desktop/workspace/BrowserProfile.tla`
- `docs/state/tla/services/desktop/workspace/BrowserEveryday.tla`
- `docs/state/tla/services/desktop/workspace/BrowserBridgeGrant.tla`
- `docs/state/tla/services/desktop/workspace/BrowserBridgeEffect.tla`
- Negative controls in `scripts/state-docs/probes/browser-profile.mjs`, `browser-everyday.mjs`, `browser-bridge-grant.mjs` and `browser-bridge-effect.mjs`, run by the state-models job.
