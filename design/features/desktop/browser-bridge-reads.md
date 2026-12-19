# Browser bridge reads

## User intent

An agent in a person's own chat can list the in-app browser's tabs, read the
page it is showing, and take a screenshot, through the conversation's built-in
tools. The list names a tab by its title and its site. A query string or a
fragment never leaves the host. A read is the document the grant was checked
against, shortened to the bridge caps, and a screenshot already fits the byte
and edge caps or it is not returned. Navigate and act are not these tools.

Reads follow the chat's access mode (Saurav, 2026-12-18). Full access and
Auto read without asking (Auto since 2026-12-19, when every browser tool
moved onto the access level). In Ask, a read with no remembered rule for its
site shows a card: **Allow** (this read), **Always allow reading this site**, or
**Deny**. Listing tabs asks once, naming the sites the list would add.

The grant chart and the effect chart already say when a read may run: a
review is answered by the person, the stamp keeps the revision it was decided
under, and the send checks it again. This feature does not add a state. It
wires those charts to the built-in tools, to the review card, and to the
desktop's webview.

## Observations and assumptions

- A review card can stay open for minutes. What the desktop said before the
  card is not what holds after it, so the gateway asks the desktop again once
  the card closes and sends only if the stamp still passes against that
  answer: the same policy revision, the tab still on the same site, the site
  still allowed.
- "Always allow reading this site" is one rule, not three. The tab list, the
  text and a picture of a site all settle under `browser_read` for that host.
- A remember choice the store or Cedar refuses leaves the read allowed once:
  the person did allow it. The next read asks again.
- The card is the conversation's app review (`nessa-agents`), the same place
  navigate and act already ask.

## Requirements

- **BREAD-001**: `browser_tabs` publishes `WindowPublicationBrowserTabs`. Each site is a `PublishedSite` (no query, no fragment). `omitted` counts only tabs that were publishable and did not fit, and the active tab is in the list.
  Required scenarios: published-tabs-strip-query
- **BREAD-002**: `browser_read` is `present_read` (NUL stripped, elements numbered from 1, text and element caps). A diff is empty only when the text and the elements both match the last delivered read. That baseline advances only when the outcome is `Ok`. The result names the document token the isolated world held for that read.
  Required scenarios: nul-safe-read, diff-baseline-on-ok-only
- **BREAD-003**: `browser_screenshot` is bytes that `fit_screenshot` already fitted. An image over the byte or edge cap is rejected. The bytes are not sliced down to the cap.
  Required scenarios: screenshot-cap-not-sliced
- **BREAD-004**: `Off`, and a host the provider does not allow, refuse the read. The refusal does not include the title or the page text.
  Required scenarios: off-refuses-without-text
- **BREAD-005**: Cedar `browser.use` and the conversation's permission mode gate every read. A grant principal is refused before the host is asked. In Ask or Auto without a matching site rule the read shows a card and does not extract until the person allows it; Deny, or a card that closes unanswered, extracts nothing. Allow is that read only. "Always allow reading this site" stores one rule for that host. After the card the gateway describes the desktop again and refuses when the revision moved, the site left the allowlist, or the tab moved to another site. A tab list asks once and names every site it would add, and sends only the stamps the person answered, each at the revision it was decided under. The card's opening and the person's answer (who, which choice, and whether "always" kept its rule) are audited before the outcome, and a card that closed unanswered or was never shown says why. After a Deny or no answer, a tab list shows only what a fresh describe still allows. The read after the card is checked by Cedar as the person who answered, so a shared-chat guest's Allow reads nothing, and whether that person may store a rule is Cedar's and the store's, asked as that person. A tab list whose answered stamps all fail that check refuses with the reason instead of listing nothing. When the turn stops the card closes and nothing is read; an answer given before the stop is still audited as given, and the stop is checked again right before the read is sent. Read and act cards are opened, waited on and closed on stop by one card step, and on both the send after an Allow is rechecked by Cedar as the person who answered; recording who answered an act card belongs to the act feature. Full access covers the three read tools. A remembered rule is that site only. Local-gateway-only access requires the local gateway.
  Required scenarios: grant-principal-refused, review-does-not-extract, ask-shows-a-card-and-allow-reads-once, denied-card-does-not-extract, always-allow-reading-this-site, site-removed-while-card-open-refuses, revision-moved-while-card-open-refuses, tab-moved-site-while-card-open-refuses, tab-list-asks-once-naming-its-sites, tab-list-keeps-the-revision-it-asked-under, denied-tab-card-is-audited-when-others-show, refused-remember-allows-once-and-says-not-kept, a-peer-answer-reads-nothing-and-stores-no-rule, a-peer-allow-on-a-tab-card-shows-nothing, a-stopped-turn-closes-its-card, a-stop-after-the-answer-keeps-the-answer, an-answer-before-a-stop-is-audited-and-reads-nothing, a-stop-during-the-fresh-describe-reads-nothing, a-lost-card-audit-fails-the-tab-list, a-tab-card-keeps-every-site-it-asked-about, card-answer-is-audited-with-who-and-kept, card-answers-keep-who-answered-and-why-it-ended, a-card-that-was-never-shown-says-why, tab-list-after-deny-uses-a-fresh-describe, ask-card-always-allow-then-no-card, full-access-reads, remembered-site-only, local-gateway-required
- **BREAD-006**: An incognito tab or a tab from another profile is omitted. Its title and its address are not in the tool result. The read script does not read cookies, storage, or `location`.
  Required scenarios: incognito-omitted, read-omits-credentials
- **BREAD-007**: A document token that is not the one in the isolated world refuses the read, and the baseline stays. A page whose origin is not the granted site refuses before the body is returned.
  Required scenarios: stale-document-refuses, site-changed-refuses
- **BREAD-008**: Each request is audited before the host is asked, and the outcome is audited after, including a refusal. An outcome audit that cannot be written returns no body. A site string that still has a query or a fragment is dropped, and a read argument that names a URL is rejected.
  Required scenarios: audit-failure-hides-body, wire-query-dropped, read-rejects-url
- **BREAD-009**: The read path does not run `browser_navigate` or `browser_act`. Those tools are registered beside the reads and go through the effect bridge. Calling them on the read entry does not ask the read bridge.
  Required scenarios: navigate-act-not-exposed
- **BREAD-010**: A local read that needs no card asks the host at most once to describe and once to extract, and that path finishes in under 300ms when the host answers immediately. A read that showed a card describes once more after it closes.
  Required scenarios: local-read-under-300ms, a-card-describes-once-more-after-it-closes
- **BREAD-011**: A remembered reading rule is stored and settled under `browser_read` for one host, and it answers `browser_tabs`, `browser_read` and `browser_screenshot` for that host. `rule.grant.reads_are_one_rule` refuses a rule stored under `browser_tabs` or `browser_screenshot`.
  Required scenarios: remembered-site-rule-covers-the-picture, cedar-refuses-exactly-the-reads-that-follow-another-rule

## Plan

- [x] `contracts` Share the diff baseline, the screenshot fit, and the wire accept path in `nessa-browser-contracts`, so the host and the gateway cannot each invent one.
- [x] `tools` Register `browser_tabs`, `browser_read`, and `browser_screenshot` on the built-in conversation server, beside `browser_navigate` and `browser_act`.
- [x] `grant` Run Cedar `browser.use` and `recheck_browser_send` on the conversation's mode, and extract only after the grant is allowed.
- [x] `audit` Record the request before the host is asked and the outcome after. A failed outcome record returns no body.
- [x] `host` Speak to the desktop on a local socket. The webview answers on its own thread, in an isolated world, and publishes sites with the query and fragment removed.
- [x] `checks` The scenarios named above.
- [x] `card` (#2350) In Ask or Auto, show the read's card instead of refusing `awaiting_review`. Answer the stamp, store "always allow reading this site" through the permission-rule store, describe again, and send only if the recheck passes.
- [x] `one-rule` Settle the three reads under `browser_read` for a site.
- [x] `story` A mock agent reads after the person presses Always allow, reads again with no card, and is denied on another site (`verification/eval/turns/stories/bread-ask-card-then-always-allow.ts`).

## State pages

`docs/state/services/desktop/workspace/browser-bridge-grant.md` and
`browser-bridge-effect.md` already record the grant, the send recheck, the
document token, and a lost answer. This feature implements those transitions
for the three reads: `Review` → person allows (`Explicit`) or allows always
(rule stored, `Explicit`) → send rechecked against a fresh describe. The
`BrowserBridgeGrant` model already has those steps (`Approve`,
`ApproveAlways`, `Send` against the current `rev`, `HostFollowsPolicy`) for
one site. A tab card covers several sites at once; each site's stamp is
answered and rechecked on its own, the same steps once per site, and who
answered enters as the principal of that recheck, which the model leaves to
Cedar. It does not change a state or a message, so those pages keep their
`sourceRevision`.

Rules stored earlier under `browser_tabs` or `browser_screenshot` no longer
match anything: reading settles under `browser_read` only. Alpha stores are
reset rather than migrated, so they are not carried over.

## What this feature does not own

| Fact | Owner |
| --- | --- |
| Whether the chat may use the browser | Cedar `browser.use` and `open_browser_bridge` |
| Which host pattern matches | `BrowserPolicyProvider` and the policy document's allowlist |
| How a read is shortened, and how a screenshot is rejected | `present_read` and `ScreenshotResult::try_new` |
| The grant and effect charts | The state pages named above |
| Navigate and act | A later phase |
