---
id: desktop-workspace-browser-bridge-grant
title: Grant an agent the use of a page
kind: statechart
status: proposed
summary: Cedar browser.use stamps the policy revision on the grant. Each tool
  can be remembered for one site. The chat's access level decides which tools
  skip the card - Ask none, Auto reading and opening pages, Full access all.
  The gateway re-checks the revision, the rule and the access level when it
  sends, and the host refuses a grant whose revision it has not applied.
parent: desktop-workspace
sources:
  - design/features/desktop/browser.md
  - docs/state/tla/services/desktop/workspace/BrowserBridgeGrant.tla
  - crates/nessa-conversation-stores/src/infrastructure/permission_rules/cedar/rules.cedar
  - crates/nessa-conversation-stores/src/infrastructure/browser_policy/cedar/policies.cedar
  - crates/nessa-conversation/src/application/browser_policy.rs
  - crates/nessa-conversation/src/application/browser_reads.rs
  - crates/nessa-conversation/src/application/service/tools/browser_act.rs
  - crates/nessa-conversation-stores/src/infrastructure/browser_audit.rs
  - src-tauri/src/preview_pane.rs
  - src/desktop/browser/browser-surface.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserBridgeGrant.tla
  config: tla/services/desktop/workspace/BrowserBridgeGrant.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T05:31:42.160Z
  config: tla/services/desktop/workspace/BrowserBridgeGrant.cfg
  modelDigest: f9073b943ff3a33e9a6926c78b4367e51df0d8c1679b5c731dc6a7391aa9c3e0
  states: 1587
  held:
    - TypeOK
    - AskAlwaysAsks
    - RulesScopedToKindAndSite
    - HostFollowsPolicy
    - ActsAskBelowFull
  broke: []
  unchecked: []
---
# Grant an agent the use of a page

The chart follows one grant: one chat, one site, one tool call. The feature
files are [In-app browser](../../../../../design/features/desktop/browser.md)
and [Browser bridge authorization](../../../../../design/features/gateway/browser-bridge-authorization.md).

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Refused: the site is not allowed
    Idle --> Granted: this tool's rule for this site, or an access level that skips this tool
    Idle --> Review: neither
    Review --> Granted: the person allows it once, or always allows this tool on this site
    Review --> Refused: the person declines
    Granted --> Sent: the revision, the rule and the access level still hold
    Granted --> Refused: one of those checks fails
    Sent --> Idle: the host has applied that revision and the site is still allowed
    Sent --> Refused: the host's revision does not match
    Refused --> Idle
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Tab id | the desktop. The project tab's `web:N`. The native key changes on every remount |
| Document token | the native host, from the commit callback on a new document, a reload or a re-open. `pushState` does not change it |
| Live, parked or closed | the desktop. It answers `tab_parked` and does not reload a tab on its own |
| Remembered rules | the permission-rule store. A browser rule extends that store with a site. It does not create a second rule list |
| Which tools an access level lets skip the card | Cedar `browser.skipReview` |
| The person's answer on the card | the existing permission review ([reviews](../../sdk/reviews.md)). This chart is the browser grant around that answer |
| Access level | the chat |
| Allowlist and its revision | the browser policy. The host holds the applied copy |

Cedar `browser.use` decides first. Only the person's own chats get it, the
org can turn it off, and the site must be allowed. That Cedar check itself is
not in the model. The model starts from the grant the gateway is holding.

The grant is stamped with the policy revision Cedar used, when the agent
asks. The stamp stays through the review card. Approving the card does not
restamp it. A site removed while the card is open is refused when the gateway
sends.

## Access levels

| Level | Skips the card |
| --- | --- |
| Ask | nothing |
| Auto | reading a page, listing tabs, a picture of a page, and opening a page |
| Full access | every browser tool |

The model has two kinds of tool call: `look` stands for reading and opening
a page (the ones Auto skips), and `act` for clicking, typing and the other
page steps (the ones Auto asks for). The code keeps a rule per tool
(`browser_read`, `browser_navigate`, `browser_act`), so it is stricter than
the model: a remembered read does not cover opening a page either. In Auto
the tab list skips the card, so it also lists blank tabs by title.

## What can be remembered

**Always allow <site>** is offered on the read, open and act cards (the tab
list card covers several sites and offers Allow and Deny only). It remembers
that one tool on that one site: allowing clicks on a site does not let the agent read
another site, and remembering reading does not let it click. Reading is one
rule under `browser_read` for the read, tab list and picture tools. A
checked-in `forbid` on `rule.grant` refuses a `browser_*` rule that has no
site.

## The send, and the host

When the gateway sends, it checks three things again: the revision is still
current, the rule still stands, and the chat's access level, read again from
the stored chat just before the send, still skips this tool. A rule kept by
"Always allow" stays even if that one send is then refused: it is the
person's answer about the site, not about the call.

Every call writes one audit trail, reading and acting alike: the request,
the card and who answered it (or why it was not shown), whether a rule was
kept or why it was refused, and, before an open or act runs, the basis it
runs on (the card, the access level, or the rule id). A basis that cannot be
written stops the call before it runs. The basis row comes before the last
check, so a call refused there reads granted, then refused; the stop, the
access level and the rule are read after that row, and nothing waits between
the last check and the send. A repeated request id is recorded as a replay. Rows are written once and never replaced: a retry of the same call whose
row differs from the first attempt's is kept beside it as the next attempt. The rule and the access level are the gateway's own, so a change after
the send is ordered after it. The host refuses a grant whose revision is not
the one it has applied. Either revision guard holds on its own. One control
removes both.

The published tab list is a copy (title and site only). The model reads the
site from the grant, not from that copy. Two agents on one tab are not modeled.
Policy revisions are 0 and 1 (`MaxRev = 1`). Sites `a` and `b` are symmetric.

To stay under the catalog cap of 2000 states, the model keeps at most one
rule, decides as soon as the agent asks, lets the rule and the mode change
only before a decision or between the grant and its send (during the card
the person's answer is the basis, and after the send a change is ordered
after it), and clears a finished request.

## The model

`BrowserBridgeGrant.tla` checks safety. Deadlock checking is off.

- **AskAlwaysAsks.** In Ask, nothing skips the card. Every grant is the
  person's or a rule's.
- **ActsAskBelowFull.** Below Full access, an action is never sent on the
  access level alone.
- **RulesScopedToKindAndSite.** A rule-granted call is for the same tool and
  site as a rule that still stood when the gateway sent it.
- **HostFollowsPolicy.** The host does not accept a grant for a site the
  policy removed before the command was sent. A policy change after the
  command was sent is marked late, and that late change is not treated as a
  stale grant. The model has no queue.

## Negative controls

The probes are `scripts/state-docs/probes/browser-bridge-grant.mjs`. Most keep
the request on site `a` so the confirming run, with the broken rule removed,
stays under the cap. The whole-tool control starts with a reading rule for
`b`, asks only on `a`, and offers no new rule.

| Control | Rule it breaks |
| --- | --- |
| Auto skips the card for actions | ActsAskBelowFull |
| Ask skips the card for reading | AskAlwaysAsks |
| send checks only that the mode skips reading | ActsAskBelowFull |
| send lets a reading grant through in any mode | AskAlwaysAsks |
| a site rule covers every kind on that site | RulesScopedToKindAndSite |
| a rule covers every site (whole-tool rule) | RulesScopedToKindAndSite |
| send skips the rule recheck | RulesScopedToKindAndSite |
| send skips the revision recheck | HostFollowsPolicy |
| approval restamps the revision and the host skips its revision check | HostFollowsPolicy |
