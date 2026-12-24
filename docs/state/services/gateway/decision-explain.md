---
id: gateway-decision-explain
title: Explain a settled decision
kind: statechart
status: implemented
parent: gateway
summary: After a person settles an ask, only that settler may attach or replace
  a short reason through decisions.explain within 10 minutes of confirmation. An
  unsettled or taken-back ask refuses explanations, and a later accepted
  explanation replaces the earlier one.
sources:
  - docs/state/tla/services/gateway/DecisionExplain.tla
  - crates/nessa-conversation-core/src/decision_explain.rs
  - crates/nessa-conversation/src/application/service/reviewing/decision_log.rs
  - crates/nessa-conversation/src/application/access_policy.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - design/features/agents/decision-settlement.md
  - design/features/desktop/decision-overview.md
sourceRevision: "c6d5f314eed3538840b1092b8deecaa479f16eb6"
diagramLinks: {}
model:
  spec: tla/services/gateway/DecisionExplain.tla
  config: tla/services/gateway/DecisionExplain.cfg
modelCheck:
  sourceRevision: "c6d5f314eed3538840b1092b8deecaa479f16eb6"
  checker: tlc-1.7.4
  date: 2026-12-20T17:02:10.829Z
  config: tla/services/gateway/DecisionExplain.cfg
  modelDigest: 9f13c8a7318824839a839e4c8b20cb41ec9f47ce153e03412e3404d6fc3e245a
  states: 96
  held:
    - TypeOK
    - OnlySettlerExplains
    - OnlyWithinExplainWindow
    - NeverExplainUnsettledOrTakenBack
    - LatestExplainWins
  broke: []
  unchecked: []
---
# Explain a settled decision

When a person picks against the agent's recommendation, the decision pill may
ask why in one optional line. `decisions.explain(askId, reason)` attaches that
text (or a dictated transcript) to the confirmed row in the project decision
log.

```mermaid
stateDiagram-v2
    [*] --> Waiting: ask_owner
    Waiting --> Pending: bind(person)
    Pending --> Waiting: take back (refused or failed send)
    Pending --> Confirmed: confirm(settledBy, settledAt)
    Confirmed --> Confirmed: decisions.explain(person, reason) [person == settledBy, now - settledAt <= 10m] / replace reason
```

## Who owns what

- **Whether the ask is confirmed, who settled it, and when**: `owner_decisions`
  in `crates/nessa-conversation-stores/src/infrastructure/store.rs`, written only by
  the settle path (`settle.rs`).
- **Who may explain an ask**: Cedar action `decisions.explain` in
  `decisions.cedar` and `ownership.cedar` (`settlerOnly`, within the 10-minute
  window `EXPLAIN_WINDOW_MS = 600_000`).
- **The 3-prompt-per-session cap on asking "Why?"**: the desktop window
  (`decision-reason.tsx`), never stored on the gateway.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `OnlySettlerExplains` | Any recorded reason was written only by the person who settled that ask. |
| `OnlyWithinExplainWindow` | Any recorded reason arrived within the allowed window after confirmation. |
| `NeverExplainUnsettledOrTakenBack` | An ask that is waiting, pending, or whose bind was taken back holds no reason. |
| `LatestExplainWins` | A second accepted `decisions.explain` replaces the earlier reason. |

The negative controls are in
[decision-explain.mjs](../../../../scripts/state-docs/probes/decision-explain.mjs).
