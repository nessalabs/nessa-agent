---
id: desktop-provider-slot
title: Show a provider's slot page on an issue
kind: statechart
status: proposed
parent: desktop-workspace
summary: An opened provider issue shows the provider's ui:// page for the
  issue.details slot in the sandboxed MCP Apps host. A new issue version
  refreshes the page; a source switch or lost access closes it. The page can
  only comment or react. Each opened page is a new instance; the gateway tags
  every call with the instance that asked, aims it at that instance's issue,
  and admits it only while that same instance is still shown.
sources:
  - docs/state/tla/services/desktop/workspace/ProviderSlot.tla
  - src/desktop/widgets/app/ui/app-view.tsx
  - crates/nessa-gateway/src/product/issue_slots.rs
  - crates/nessa-gateway/src/providers/slot_pages.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProviderSlot.tla
  config: tla/services/desktop/workspace/ProviderSlot.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:39:08.399Z
  config: tla/services/desktop/workspace/ProviderSlot.cfg
  modelDigest: 0f8467dcbbabb6fd4f3c0489e4e00fbf6c6081a61bcd91ce604d3ffa2d619b2d
  states: 900
  held:
    - ShownIsCurrent
    - ShownOnlyWithAccess
    - SentOnlyWrites
    - SentToItsOwnIssue
    - SentFromLivePage
    - SentWithinGrant
  broke: []
  unchecked: []
---
# Show a provider's slot page on an issue

Providers are MCP servers (Saurav, 2026-12-17, #2283), and their UI is MCP UI:
a provider lists a `ui://` page per named slot. The first slot is
`issue.details`, the extras area of an opened issue. An empty slot shows the
plain issue.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Shown: issue opened, access holds
    Shown --> Shown: new issue version, page gets new input
    Shown --> Closed: closed
    Shown --> Closed: source switched
    Shown --> Closed: access lost
```

| Fact | Owner | The slot page |
| --- | --- | --- |
| The issue's shared fields and `native` | saved mirror (PROVIDER-024) | gets a copy of the current version |
| Which tools a page may call | the contract: `provider_comment` and `provider_react` only | asks |
| Which issue a call is for, and its intent | the gateway, from the slot's current input | never names one |
| Whether a call may run | the gateway at admission: the asking page instance is the one shown, Cedar | never decides |
| Network access | none, whatever CSP the provider declares | runs offline |

A call still waiting when its page closes is never admitted, even if a page
opens again for the same issue: closing, a source switch and lost access each
end the instance, and a reopened page is a new one. A call admitted while access
held can still reach the provider after access ends, because a sent request
cannot be recalled; Cedar decides at admission.

## Model coverage

The [model](../../../tla/services/desktop/workspace/ProviderSlot.tla) lets the
page ask for any tool on any issue, admits and applies calls in separate
steps, and lets the issue change, the page close and reopen on either issue,
the source switch, or access end and come back between them. It checks that a
shown page is for the current version and source and only while access holds,
and that every call sent was a write, came from the page instance shown at
admission, was aimed at that page's issue, and was admitted for the current
source while access held.

## As built

The gateway holds each page instance, one per `issue.slot` answer that
carries a page, on the connection that asked
(`crates/nessa-gateway/src/providers/slot_pages.rs`). The model's steps map
onto it so:

| Model step | Where |
| --- | --- |
| Open | `issue.slot` mints a fresh `pageId` with the issue, its source version, the provider grant and the item version it was read under, only for a page that matches the product's `IssueSlotPage` shape (byte bounds included); a connection already holding `issue_slots.connection_pages` open is refused `issue_slot_capacity`, so no shown page is ever pushed out |
| Close | `issue.slotClose` (asked of no policy: it only releases this connection's own state), or the connection ending, which ends every instance it holds and opens no more, so a call still waiting on the provider is refused at the last check |
| Ask | the page's `tools/call`, which the window sends as `issue.slotCall` naming only its `pageId` (`src/desktop/issues/adapters/app/slot-app.ts`) |
| Admission | `issue.slotCall`: params match the product's `IssueSlotCallParams` shape, the instance is open here for this owner, the issue policy admits the owner now, the source version, grant and item version are the ones it opened under, and the provider still lists the slot |
| SwitchSource, Revoke | a call that finds another source version, a revoked link (from any provider step), another grant, a moved item, a slot the provider no longer lists, or a board the owner policy refuses ends the instance before it refuses, so access that comes back revives nothing; after the last provider read the source version and the open instance are checked once more, then the write goes to the provider |

Behind `ProviderSlots` (`crates/nessa-gateway/src/providers/slots.rs`) the
saved mirrors and the provider MCP client own every provider fact: which issue
mirrors what, its scope, handle, version, `native` and grant, which pages the
provider lists, and how a write is sent once. The gateway owns only what a
slot is given, the one `slotInput` built from that link and checked against
its own copy of the provider contract, and the two writes, aimed at the slot's
own issue whatever the page said.

A call names an instance and never an issue, so the target is always the
instance's own issue (`SentToItsOwnIssue`), and only an open instance is
admitted (`SentFromLivePage`). The socket tests in
`crates/nessa-gateway/tests/product/socket/subscriptions/issue_slots.rs` hold
each refusal.

