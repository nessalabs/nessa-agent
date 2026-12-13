# Browser bridge reads

## User intent

An agent in a person's own chat can list the in-app browser's tabs, read the
page it is showing, and take a screenshot, through the conversation's built-in
tools. The list names a tab by its title and its site. A query string or a
fragment never leaves the host. A read is the document the grant was checked
against, shortened to the bridge caps, and a screenshot already fits the byte
and edge caps or it is not returned. Navigate and act are not these tools.

The grant chart and the effect chart already say when a read may run. This
feature does not add a state. It wires those charts to the built-in tools and
to the desktop's webview.

## Requirements

- **BREAD-001**: `browser_tabs` publishes `WindowPublicationBrowserTabs`. Each site is a `PublishedSite` (no query, no fragment). `omitted` counts only tabs that were publishable and did not fit, and the active tab is in the list.
  Required scenarios: published-tabs-strip-query
- **BREAD-002**: `browser_read` is `present_read` (NUL stripped, elements numbered from 1, text and element caps). A diff is empty only when the text and the elements both match the last delivered read. That baseline advances only when the outcome is `Ok`. The result names the document token the isolated world held for that read.
  Required scenarios: nul-safe-read, diff-baseline-on-ok-only
- **BREAD-003**: `browser_screenshot` is bytes that `fit_screenshot` already fitted. An image over the byte or edge cap is rejected. The bytes are not sliced down to the cap.
  Required scenarios: screenshot-cap-not-sliced
- **BREAD-004**: `Off`, and a host the provider does not allow, refuse the read. The refusal does not include the title or the page text.
  Required scenarios: off-refuses-without-text
- **BREAD-005**: Cedar `browser.use` and the conversation's permission mode gate every read. A grant principal is refused before the host is asked. Ask without a matching site rule does not extract. Full access covers the three read tools. A remembered rule is that site only. Local-gateway-only access requires the local gateway.
  Required scenarios: grant-principal-refused, review-does-not-extract, full-access-reads, remembered-site-only, local-gateway-required
- **BREAD-006**: An incognito tab or a tab from another profile is omitted. Its title and its address are not in the tool result. The read script does not read cookies, storage, or `location`.
  Required scenarios: incognito-omitted, read-omits-credentials
- **BREAD-007**: A document token that is not the one in the isolated world refuses the read, and the baseline stays. A page whose origin is not the granted site refuses before the body is returned.
  Required scenarios: stale-document-refuses, site-changed-refuses
- **BREAD-008**: Each request is audited before the host is asked, and the outcome is audited after, including a refusal. An outcome audit that cannot be written returns no body. A site string that still has a query or a fragment is dropped, and a read argument that names a URL is rejected.
  Required scenarios: audit-failure-hides-body, wire-query-dropped, read-rejects-url
- **BREAD-009**: The read path does not run `browser_navigate` or `browser_act`. Those tools are registered beside the reads and go through the effect bridge. Calling them on the read entry does not ask the read bridge.
  Required scenarios: navigate-act-not-exposed
- **BREAD-010**: A local read asks the host at most once to describe and once to extract, and that path finishes in under 300ms when the host answers immediately.
  Required scenarios: local-read-under-300ms

## Plan

- [x] `contracts` Share the diff baseline, the screenshot fit, and the wire accept path in `nessa-browser-contracts`, so the host and the gateway cannot each invent one.
- [x] `tools` Register `browser_tabs`, `browser_read`, and `browser_screenshot` on the built-in conversation server, beside `browser_navigate` and `browser_act`.
- [x] `grant` Run Cedar `browser.use` and `recheck_browser_send` on the conversation's mode, and extract only after the grant is allowed.
- [x] `audit` Record the request before the host is asked and the outcome after. A failed outcome record returns no body.
- [x] `host` Speak to the desktop on a local socket. The webview answers on its own thread, in an isolated world, and publishes sites with the query and fragment removed.
- [x] `checks` The scenarios named above.

## State pages

`docs/state/services/desktop/workspace/browser-bridge-grant.md` and
`browser-bridge-effect.md` already record the grant, the send recheck, the
document token, and a lost answer. This feature implements those transitions
for the three reads. It does not change a state or a message, so those pages
keep their `sourceRevision`.

## What this feature does not own

| Fact | Owner |
| --- | --- |
| Whether the chat may use the browser | Cedar `browser.use` and `open_browser_bridge` |
| Which host pattern matches | `BrowserPolicyProvider` and the policy document's allowlist |
| How a read is shortened, and how a screenshot is rejected | `present_read` and `ScreenshotResult::try_new` |
| The grant and effect charts | The state pages named above |
| Navigate and act | A later phase |
