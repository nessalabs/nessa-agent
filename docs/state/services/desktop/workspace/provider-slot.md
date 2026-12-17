---
id: desktop-provider-slot
title: Show a provider's slot page on an issue
kind: statechart
status: proposed
parent: desktop-workspace
summary: An opened provider issue shows the provider's ui:// page for the
  issue.details slot in the sandboxed MCP Apps host. A new issue version
  refreshes the page; a source switch or lost access closes it. The page can
  only comment or react, and the gateway aims every call at the page's own issue
  and admits it only while the page is shown for the current source and access
  holds.
sources:
  - docs/state/tla/services/desktop/workspace/ProviderSlot.tla
  - src/desktop/widgets/app/ui/app-view.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProviderSlot.tla
  config: tla/services/desktop/workspace/ProviderSlot.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:35:13.223Z
  config: tla/services/desktop/workspace/ProviderSlot.cfg
  modelDigest: bc07d438e7d4b3b53fca894903e90c5e89f043190bff6f3bfbc9954debe3f437
  states: 261
  held:
    - ShownIsCurrent
    - ShownOnlyWithAccess
    - SentOnlyWrites
    - SentToItsOwnIssue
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
| Whether a call may run | the gateway at admission: shown, current source, Cedar | never decides |
| Network access | none, whatever CSP the provider declares | runs offline |

A call admitted while access held can still reach the provider after access
ends, because a sent request cannot be recalled; Cedar decides at admission.

## Model coverage

The [model](../../../tla/services/desktop/workspace/ProviderSlot.tla) lets the
page ask for any tool on any issue, admits and applies calls in separate
steps, and lets the issue change, the source switch or access end between
them. It checks that a shown page is for the current version and source and
only while access holds, and that every call sent was a write, aimed at the
page's own issue, admitted for the current source while access held.
