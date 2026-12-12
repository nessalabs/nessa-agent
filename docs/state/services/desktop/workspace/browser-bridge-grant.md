---
id: desktop-workspace-browser-bridge-grant
title: Grant an agent the use of a page
kind: statechart
status: proposed
summary: Cedar browser.use stamps the policy revision on the grant. A read can
  be remembered for one site, or covered by Full access. Navigate and act are
  always asked. The gateway re-checks the revision, the rule and Full access
  when it sends, and the host refuses a grant whose revision it has not applied.
parent: desktop-workspace
sources:
  - design/features/desktop/browser.md
  - docs/state/tla/services/desktop/workspace/BrowserBridgeGrant.tla
  - crates/nessa-conversation/src/infrastructure/permission_rules/cedar/rules.cedar
  - src-tauri/src/preview_pane.rs
  - src/desktop/browser/browser-surface.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/BrowserBridgeGrant.tla
  config: tla/services/desktop/workspace/BrowserBridgeGrant.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-12T21:15:26.219Z
  config: tla/services/desktop/workspace/BrowserBridgeGrant.cfg
  modelDigest: 2bc54259e82adf9cb93f7d6b6efaae854376dcbe66cdd3ff3d9a6b0b19330fac
  states: 1444
  held:
    - TypeOK
    - ActsAlwaysAsked
    - RulesScopedToSite
    - HostFollowsPolicy
    - ModeStillFull
  broke: []
  unchecked: []
---
# Grant an agent the use of a page

The chart follows one grant: one chat, one site, one read or one action. The
feature file is [In-app browser](../../../../../design/features/desktop/browser.md).

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Asked: a read or an action on a site
    Asked --> Refused: the site is not allowed
    Asked --> Granted: a read covered by this site's rule, or by Full access
    Asked --> Review: an action, or a read with neither
    Review --> Granted: the person allows it once, or always allows reading this site
    Review --> Refused: the person declines
    Granted --> Sent: the revision, the rule and Full access still hold
    Granted --> Refused: one of those checks fails
    Sent --> Accepted: the host has applied that revision and the site is still allowed
    Sent --> Refused: the host's revision does not match
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Tab id | the desktop. The project tab's `web:N`. The native key changes on every remount |
| Document token | the native host, from the commit callback on a new document, a reload or a re-open. `pushState` does not change it |
| Live, parked or closed | the desktop. It answers `tab_parked` and does not reload a tab on its own |
| Remembered rules | the permission-rule store. A browser rule extends that store with a site. It does not create a second rule list |
| The person's answer on the card | the existing permission review ([reviews](../../sdk/reviews.md)). This chart is the browser grant around that answer |
| Access mode | the chat |
| Allowlist and its revision | the browser policy. The host holds the applied copy |

Cedar `browser.use` decides first. Only the person's own chats get it, the
org can turn it off, and the site must be allowed. That Cedar check itself is
not in the model. The model starts from the grant the gateway is holding.

The grant is stamped with the policy revision Cedar used, at `Decide`. The
stamp stays through the review card. Approving the card does not restamp it.
A site removed while the card is open is refused when the gateway sends.

## What can be remembered

**Always allow reading this site** is offered for a read, and the rule covers
that one site. The permission-rule schema gains a `site` attribute on the rule
row and the tool resource. A checked-in `forbid` on `rule.grant`, with the
site in context, refuses a `browser_*` rule that has no site, and refuses any
remembered rule for navigate or act. The evaluator matches tool, source and
workspace only, so the site has to be in that context for the forbid to see
it. `rules.cedar` does not have this forbid yet. It is a later change named
in the feature file.

Full access covers reads only. Navigate and act are always asked, and the
card shows the destination URL.

## The send, and the host

When the gateway sends, it checks three things again: the revision is still
current, the rule still stands, and a Full-access grant is still in Full
access. The host refuses a grant whose revision is not the one it has applied.
Either guard holds on its own. One control removes both.

The published tab list is a copy (title and site only). The model reads the
site from the grant, not from that copy. Two agents on one tab are not modeled.
Policy revisions are 0 and 1 (`MaxRev = 1`). Sites `a` and `b` are symmetric.

## The model

`BrowserBridgeGrant.tla` checks safety. Deadlock checking is off.

- **ActsAlwaysAsked.** No remembered rule and no access mode covers an action,
  and an action is never remembered.
- **RulesScopedToSite.** A rule-granted read is for a site whose rule still
  stood when the gateway sent it.
- **ModeStillFull.** A Full-access grant is used only while the chat is still
  in Full access.
- **HostFollowsPolicy.** The host does not accept a grant for a site the
  policy removed before the command was sent. A policy change after the
  command was sent is marked late, and that late change is not treated as a
  stale grant. The model has no queue.

## Negative controls

The probes are `scripts/state-docs/probes/browser-bridge-grant.mjs`.

Five of them grow past the catalog cap of 2000 states once the broken rule is
removed, so the checker's confirming run would leave the other rules
unchecked. Those five keep the verified guard change and also keep the
request on site `a`. The model treats `a` and `b` as symmetric. The named
rule still breaks, and the confirming run stays under the cap. The whole-tool
control and the approval-restamp control still range over both sites.

| Control | Rule it breaks | Confirming states |
| --- | --- | --- |
| always-allow offered for actions | ActsAlwaysAsked | 1380, request kept on site `a` |
| Full access covers actions | ActsAlwaysAsked | 1640, request kept on site `a` |
| a rule covers every site (whole-tool rule) | RulesScopedToSite | 1896, both sites |
| send skips the rule recheck | RulesScopedToSite | 1388, request kept on site `a` |
| send skips the revision recheck | HostFollowsPolicy | 779, request kept on site `a` |
| approval restamps the revision and the host skips its revision check | HostFollowsPolicy | 1948, both sites. Removes the stamp and the host's own check |
| send skips the access-mode recheck | ModeStillFull | 1382, request kept on site `a` |

The unpinned confirming runs for the five pinned controls are 2878, 3398,
2894, 2112 and 2882 states. The model file is unchanged.
