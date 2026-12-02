---
id: gateway-issue-scan-clock
title: Start a GitHub issue scan on GitHub's clock
kind: statechart
status: implemented
parent: gateway
summary: A GitHub issue scan takes its start time from the Date header of its
  first page, less a margin, so an edit is never left below the watermark
  however far this machine's clock is from GitHub's.
sources:
  - docs/state/tla/services/gateway/IssueScanClock.tla
  - crates/nessa-issues/src/application/sync.rs
  - crates/nessa-issues/src/application/source_ports.rs
  - crates/nessa-server/src/composition/issues.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueScanClock.tla
  config: tla/services/gateway/IssueScanClock.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T07:09:35.086Z
  config: tla/services/gateway/IssueScanClock.cfg
  modelDigest: 18825b04d3f4119b668597c70e8b83a1dc3c05402c9522ccc502756d478758ff
  states: 1233
  held:
    - NoEditLost
  broke: []
  unchecked: []
---
# Start a GitHub issue scan on GitHub's clock

A project that takes its issues from GitHub scans
`issues?since=<watermark>` ([Follow a GitHub issue](issue-mirror-follow.md)).
When a scan has listed everything, the watermark moves to the time the scan
began, less five minutes. GitHub stamps `updated_at` on its own clock, so
that time must be GitHub's too: a scan that began on this machine's clock
while it ran more than five minutes ahead of GitHub's would set a watermark
past an edit it never listed, and the mirror would keep the old title until
the issue changed again.

```mermaid
stateDiagram-v2
    [*] --> idle
    idle --> answering: first page asked
    answering --> scanning: first page answered, began = its Date less 5 min
    answering --> scanning: no Date header, began = this clock less 5 min
    scanning --> scanning: next page
    scanning --> idle: everything listed, watermark = began
```

- **GitHub's Date is the authority.** The first page's `Date` header is
  GitHub's clock no earlier than the query ran. The margin covers the time
  between the query and the header.
- **Only the first page sets it.** A scan that goes on over later runs, or
  starts again from its first page because the listing moved, keeps the
  start it already has: an earlier start only lists more.
- **This machine's clock is the fallback**, only when an answer has no
  `Date` header.
- The newest `updated_at` seen is not used: an edit to an early page while
  later pages are read can be stamped before an issue seen later.

## Model coverage

[IssueScanClock.tla](../../tla/services/gateway/IssueScanClock.tla) models
GitHub's clock passing, edits stamped on it, the query and its answer
arriving up to `Latency` later, with this machine's clock `Skew` ahead. It
checks:

| Rule | Meaning |
|---|---|
| NoEditLost | An edit not yet followed is at or after the watermark, so the next scan lists it. |

Negative controls are in `scripts/state-docs/probes/issues-github.mjs`.
