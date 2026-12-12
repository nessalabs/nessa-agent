# In-app browser

## User intent

The desktop browser keeps one sign-in per install, opens SSO pop-ups as sheets
the tab owns, and can be used like a normal browser. An agent reads and, later,
acts on a page only through the conversation's own tools, with a grant that is
checked again at send time and an effect that runs on the document the person
approved. An org can set the allowlist, the proxy and the extra certificates,
and the person sees that policy as read-only.

The current browser tab is
[Browser tab in the right panel](browser-tab.md). This feature is the kept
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
- Pop-ups use `NewWindowResponse::Create` and show as sheets. Their redirects
  use the same rules as the tab. A pop-up closes with its tab. `window.close()`
  needs a wry hook that does not exist yet.
- WebRTC and some service-worker fetches skip the navigation rules. The proxy
  is the backstop.
- The agent bridge is the conversation MCP tools `browser_tabs`,
  `browser_read` and `browser_screenshot`, and later `browser_navigate` and
  `browser_act`. Reads follow the chat's access mode. Navigate and act are
  always asked, and the card shows the destination URL.
- Settings › Browser is short: Search with (Google, Bing, DuckDuckGo, or a
  custom URL containing `%s`), then Sign-ins, Network, and Agents (Off, This
  computer, Any gateway). While an agent uses a tab, the tab takes a light
  accent tint and its favicon a soft accent ring.
- The passkey entitlement lives in a separate entitlements file added only by
  official signing. The app checks at runtime whether it holds it, and
  otherwise tells the site's passkey ask that it is not available in this
  build. That file is not part of this change.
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
- **BROWSER-012**: Command-click and `target=_blank` open a new tab. The context menu can open a link in a new tab, copy a link, and save an image. A site can be pinned to the project. Find, per-site zoom, print and full screen video work in the tab. Nessa can be registered for http and https so an outside link opens in a tab.
  Required scenarios: cmd-click-opens-tab, context-menu-opens-tab, pin-site-to-project, find-in-page, per-site-zoom, print-page, fullscreen-video, default-browser-opens-link
- **BROWSER-013**: On a build that holds the passkey entitlement, the site's WebAuthn request reaches the platform. On a build that does not, the app tells the site it is not available in this build and offers to open the page in the system browser. The entitlement file is added only by official signing.
  Required scenarios: passkey-unavailable-fallback
- **BROWSER-014**: A client certificate and an extra CA from the browser policy are used for the site that asks, and a custom CA in the stack is trusted for that site.
  Required scenarios: mtls-custom-ca
- **BROWSER-015**: When the org sets the allowlist, the proxy or the certificates, Settings shows them read-only with a Managed by tag. Shrinking the allowlist closes every view and reopens them on the new rules. A proxy change keeps the sign-in.
  Required scenarios: shrink-closes-and-proxy-keeps-signin
- **BROWSER-016** [model]: Navigate and act are always asked. A remembered rule never covers an action, and Full access never covers an action.
  Model rules: desktop-workspace-browser-bridge-grant#ActsAlwaysAsked
- **BROWSER-017** [model]: A remembered allow covers one site. A rule with no site, and a rule that would cover every site, is refused. A rule that no longer stands is not used when the gateway sends.
  Model rules: desktop-workspace-browser-bridge-grant#RulesScopedToSite
- **BROWSER-018** [model]: The grant keeps the policy revision from the decision. A site removed while the card is open is refused at send time, and the host refuses a grant whose revision it has not applied.
  Model rules: desktop-workspace-browser-bridge-grant#HostFollowsPolicy
- **BROWSER-019** [model]: A read granted because the chat is in Full access is sent only while the chat is still in Full access.
  Model rules: desktop-workspace-browser-bridge-grant#ModeStillFull
- **BROWSER-020**: On a local gateway, a read of a typical page answers in under 300 ms. The read is text plus a numbered element list. A screenshot is taken only when the agent asks for one.
  Required scenarios: local-read-under-300ms
- **BROWSER-021** [model]: An effect runs on the document the grant was approved for. The page checks the document token in the same task that acts.
  Model rules: desktop-workspace-browser-bridge-effect#EffectOnApprovedDoc
- **BROWSER-022** [model]: A request whose effect landed is never reported as refused. A lost answer is reported as unconfirmed, it may have happened. A resend returns the stored answer.
  Model rules: desktop-workspace-browser-bridge-effect#NoFalseRefusal
- **BROWSER-023** [model]: The gateway reports ok only for the answer that carries the request id it is waiting on.
  Model rules: desktop-workspace-browser-bridge-effect#OkIsItsOwn
- **BROWSER-024** [model]: After the agent is told unconfirmed, the host does not run that command.
  Model rules: desktop-workspace-browser-bridge-effect#NoRunAfterGiveUp

## Plan

- [x] `model` `BrowserProfile.tla` and `scripts/state-docs/probes/browser-profile.mjs` (BROWSER-001 through BROWSER-006).
- [x] `model` `BrowserEveryday.tla` and `scripts/state-docs/probes/browser-everyday.mjs` (BROWSER-008 through BROWSER-011).
- [x] `model` `BrowserBridgeGrant.tla` and `scripts/state-docs/probes/browser-bridge-grant.mjs` (BROWSER-016 through BROWSER-019).
- [x] `model` `BrowserBridgeEffect.tla` and `scripts/state-docs/probes/browser-bridge-effect.mjs` (BROWSER-021 through BROWSER-024).
- [ ] `unit` A small host-pattern matcher crate that the browser policy and egress can both adopt.
- [ ] `unit` A `site` attribute on the permission-rule row, and a `forbid` on `rule.grant` in `rules.cedar` that refuses a `browser_*` rule with no site and any remembered rule for navigate or act. The site is in the evaluator context.
- [ ] `unit` wry patches, sent upstream and pinned on a fork: authentication challenge, pop-up close on three operating systems, Windows `FrameNavigationStarting`, and isolated content worlds.
- [ ] `eval` P1 scenarios: a cookie survives restart and park, the address field searches the chosen engine, a pop-up redirects and closes with `window.close()` and with its tab.
- [ ] `eval` P1b scenarios named on BROWSER-012, plus a download in the list and a remembered permission answer.
- [ ] `eval` P2 scenarios named on BROWSER-013 and BROWSER-014.
- [ ] `eval` P3 scenario `shrink-closes-and-proxy-keeps-signin`.
- [ ] `eval` P4: a mock agent reads a fake SSO page after approval, a navigation in between refuses, a site removed while the card is open refuses, a lost answer is unconfirmed, and `local-read-under-300ms`.
- [ ] `eval` P5: a mock agent acts after approval, and a resend does not act twice.

## Adversarial review

Rounds 1 and 2 reviewed the plan and the three copied models, and their
fixes are already in those files. This round reviews the pages in this
repository, the probes, and the everyday model. It was done by the same
author that added the pages.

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
