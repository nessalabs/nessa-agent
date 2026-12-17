---
id: desktop-provider-slot
title: Show a provider's slot page on an issue
kind: statechart
status: proposed
parent: desktop-workspace
summary: An opened provider issue shows the provider's ui:// page for the
  issue.details slot in the sandboxed MCP Apps host. A provider change to the
  issue, a source switch or lost access closes the page, and the gateway admits
  a slot action only at the issue version and source the page was opened for,
  while access holds.
sources:
  - docs/state/tla/services/desktop/workspace/ProviderSlot.tla
  - src/desktop/widgets/app/ui/app-view.tsx
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/ProviderSlot.tla
  config: tla/services/desktop/workspace/ProviderSlot.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T06:06:09.707Z
  config: tla/services/desktop/workspace/ProviderSlot.cfg
  modelDigest: f9e9bdb7180a4f9076abd70ceba85354031e6bfb7a9d570093f1f289cb930c86
  states: 276
  held:
    - ShownIsCurrent
    - ShownOnlyWithAccess
    - LandedWasPermitted
    - LandedWasCurrent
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
    Shown --> Closed: closed
    Shown --> Closed: provider changed the issue
    Shown --> Closed: source switched
    Shown --> Closed: access lost
```

| Fact | Owner | The slot page |
| --- | --- | --- |
| The issue's shared fields and `native` | saved mirror (PROVIDER-024) | gets a copy for one version |
| Whether an action may run | gateway, at dispatch: version, source, Cedar | never decides |
| What an action does | the provider's own tool | calls it through the app-call path |

A page opened for one version never acts on a newer one: the gateway compares
the version and source carried by the call with the current ones at dispatch.

## Model coverage

The [model](../../../tla/services/desktop/workspace/ProviderSlot.tla) checks
that a shown page is for the current version and source, is shown only while
access holds, and that every action that landed was current and permitted.
