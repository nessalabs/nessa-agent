---
id: gateway-attachments-publish-the-same-file-again
title: Publish the same file again
kind: statechart
status: implemented
parent: gateway-attachments
summary: Bytes already the newest record of their name are not recorded again;
  any other publish appends a record, so Outputs always shows what the last
  publish was told it kept.
sources:
  - docs/state/tla/services/gateway/attachments/PublishAgain.tla
  - crates/nessa-sdk/src/application/agent_execution/sessions/manager.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/attachments/PublishAgain.tla
  config: tla/services/gateway/attachments/PublishAgain.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T06:18:02.415Z
  config: tla/services/gateway/attachments/PublishAgain.cfg
  modelDigest: 9a07f58f1a3b1dfeba69e35f430f1557e2608876bdcfd53dcd1e393a5123ba4d
  states: 1348
  held:
    - ShowsLastAnswered
  broke: []
  unchecked: []
---
# Publish the same file again

Part of [Publish a file to Outputs](publish-a-file-to-outputs.md). An agent
that publishes the same bytes over and over in one turn should not fill the
conversation's records, so a publish whose bytes, lease, turn and person
match a record already kept is answered without a new record. That match is
taken only against the newest record of the same name.

```mermaid
stateDiagram-v2
    [*] --> Compare: record asked
    Compare --> Answered: same as the name's newest record, nothing appended
    Compare --> Appended: anything else, room left
    Compare --> Refused: no room / outputs_full
    Answered --> [*]
    Appended --> [*]
    Refused --> [*]
```

Every record of a name is a version of one artifact
([Artifact ids and versions](../artifact-versions.md)); a publish answered
here adds no version.

Matching against any earlier record breaks Outputs: publish `v1`, then
`v2`, then `v1` again, and the third call would be told `held` while
Outputs still shows `v2`.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `ShowsLastAnswered` | Outputs shows the bytes the last answered publish was told were kept. |

| Control | Breaks |
|---|---|
| Treat the same bytes as recorded when any earlier record has them | `ShowsLastAnswered` |

The control is in
[`scripts/state-docs/probes/publish-file.mjs`](../../../../../scripts/state-docs/probes/publish-file.mjs).

## Model coverage

Disposition: direct model, proposed.
