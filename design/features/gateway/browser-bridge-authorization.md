# Browser bridge authorization

## User intent

A person can let an agent read one site from then on ("Always allow reading
this site"), and can take that back from Settings › Browser › Agents. Reading
follows the chat's access mode. Navigating and acting always ask. A shared
chat cannot use the browser. The organization can turn the browser off, or
limit it to the local gateway. A grant is for the policy revision in force
when it was stamped, and that stamp does not move while its review card is
open.

This track is the permission-rule `site` attribute and the Cedar decisions.
It does not open a webview, draw Settings, or change `docs/state/`.

## Observations and assumptions

- A remembered rule is already one tool in one workspace, stored in
  `permission-rules.sqlite3` and admitted by `rules.cedar`. A site is another
  attribute of that row, not a second catalog.
- Cedar answers allow or deny. "May this chat use the browser on this site?"
  and "may this read skip the review card?" are different questions, so they
  are `browser.use` and `browser.skipReview` in one bundle. Asking is not a
  denial of use.
- Whether a stored rule answers a review is already Cedar, one JSON policy
  per row. A row the grant policy would refuse is not installed as one of
  those policies. The row stays, so Settings can still remove it.
- This build does not migrate a version-2 rules file. Opening one is a
  version error. A row whose site is not a host refuses the file, the same
  way any other unreadable rule row does, and does not panic.
- A host is one DNS name of at least two labels. `localhost`, a name ending
  in `.localhost`, and a numeric loopback address are the machine, not a
  site. A hosts-file name such as `wiki.test` is a site and can be
  allowlisted. Names that resolve to loopback through a public suffix, such
  as `lvh.me`, stay ordinary DNS names; the allowlist is what admits them.
- The host bridge that calls these decisions is another track. Nothing here
  sends a browser action. The evaluation suite cannot play the card until
  that call exists.

## State

`BrowserBridgeGrant` is the stamp. It is created only after `browser.use`
allows, and it does not change its revision.

| State | Event | Next | Send |
| --- | --- | --- | --- |
| Review | person allows | Explicit | not yet |
| Review | policy revision changes | Review | stale revision |
| Review | send | Review | awaiting the person |
| Explicit | send, same revision, `browser.use` still allows | Explicit | allowed |
| Explicit | revision changes | Explicit | stale revision |
| Full read | send, mode still full, same revision, use allows | Full read | allowed |
| Full read | mode is ask or auto | Full read | mode no longer full |
| Full read | revision changes | Full read | stale revision |
| Remembered site | send, same rule still allows that site, same revision, use allows | Remembered | allowed |
| Remembered site | rule revoked or site differs | Remembered | rule no longer matches, or other site |
| Navigate or act, any mode | open | Review | always the card |
| Any | send for a different site | same state | other site |

A refused send leaves the stamp and its record as they were.

## Alternatives

- **Migrate version 2 by adding a nullable column.** Rejected. This repository
  does not migrate a local dataset, and a shim that reads both shapes is a
  second contract.
- **Encode the site in the tool name** (`browser_read@wiki.corp.example`).
  Rejected. The tool name is what `rule.grant` and settle already match. A
  site is an attribute of that match, and Settings lists it on its own.
- **A separate trusted-sites file**, beside `trusted-apps.json`. Rejected.
  List and remove already belong to the permission-rule catalog. A second
  file would be a second owner of "always allow".
- **Decide the review card in Rust** from the access mode. Rejected. Whether
  a read may skip the card is a policy decision. `browser.skipReview` owns
  it. Rust stamps the revision and asks again on send.
- **Recheck by running the policy only, with no stamp.** Rejected. A later
  revision that still lists the site would pass, and the card would not be
  holding the revision it was opened under.

## Requirements

- **BRIDGE-001**: A `browser_*` rule with no site is not a grant, and neither
  is any remembered rule for `browser_navigate` or `browser_act`. A read rule
  for one site does not answer another site. Reading a site is one rule,
  stored under `browser_read`; a rule under `browser_tabs` or
  `browser_screenshot` is refused (BREAD-011).
  Required scenarios: acts-always-asked, rules-scoped-to-site
- **BRIDGE-002**: `browser.use` allows only the person's own chat, only when
  agent access is on, or local-gateway-only and this gateway is local, and
  only for a site on the allowlist. The grant keeps the policy revision from
  when it was stamped. A send at another revision is refused. A full-access
  read is refused on send once the chat is no longer full access.
  Required scenarios: host-follows-policy, mode-still-full
- **BRIDGE-003**: Remembering, listing, and removing a site rule record the
  site, the effect change, and who did it. A refused grant writes nothing. A
  refused send keeps the stamp's record.
  Required scenarios: audit-history

## Plan

- [x] `site-attribute` Store `site` on the permission rule and its audit row.
  List and revoke already return and delete by id; the listed row carries the
  site. Version 3, no upgrade from version 2.
- [x] `browser-use` Cedar `browser.use` and `browser.skipReview`, and
  `BrowserBridgeGrant` as the stamp the send rechecks.
- [x] `rule-grant-forbid` Checked-in forbids on `rule.grant` for a browser
  tool with no site, and for navigate and act.
- [x] `policy-table` Mutation tables for `rules.cedar` and `policies.cedar`.

## Adversarial review

The first cut let the store reject navigate and act on its own, beside the
`rule.grant` forbid. That is a second owner: a later edit to the forbid would
leave the store deciding. The store now only rejects a site it cannot read as
a host. A well-formed row the grant policy forbids is left in the file, omitted
from settle by asking that policy, and still listed so it can be removed.

A later cut also refused a site on a non-browser tool in `remember`, before
Cedar. `rule.grant.site_only_on_reads` owns that refusal. A smuggled `Bash`
row with a site opens, does not settle, and can be removed.

`localhost`, `127.0.0.1`, and `[::1]` are not sites: one remembered rule would
name the machine. `app.localhost` is the same fact. Browsers resolve
`*.localhost` to loopback, and a public origin already rejects that shape.
`Site::parse` rejects it too. Local development uses a two-label hosts-file
name such as `wiki.test`.

A send that only re-ran `browser.use` would accept a new revision that still
lists the site. The stamp is compared first, and a mismatch is its own
refusal, before Cedar is asked. The grant has no way to replace its revision.

Preferring a remembered site rule over full access matters: if full access
won, leaving full access would refuse a send the remembered rule still
allows. The remembered rule is asked first.

`browser.skipReview` is a second action because folding "ask" into a deny of
`browser.use` would refuse the browser in an ask-mode chat, which is the
opposite of showing a card.

`rule.grant.browser_needs_site` names only the three reads. Navigate and act
are already refused by `rule.grant.browser_acts` with or without a site, so
listing them in both forbids is a change the mutation table cannot see.

## Verification

- `crates/nessa-conversation/tests/conversation/browser_bridge_grant.rs`
- `crates/nessa-conversation/tests/conversation/browser_policy_table.rs`
- `crates/nessa-conversation/tests/conversation/permission_rule_site.rs`
- `crates/nessa-conversation/tests/conversation/browser_site.rs`
- The `rule.grant` rows in `permission_rules/cedar/evaluator.rs`.

No evaluation story: the host bridge that would open a card from a chat is
another track, and this track does not call `open_browser_bridge` from a turn.
No `docs/state/` page: this track is forbidden to edit those, and the stamp's
table is the one above.
