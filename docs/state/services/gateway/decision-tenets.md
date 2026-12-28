---
id: gateway-decision-tenets
title: Project rules and rule questions
kind: statechart
status: implemented
parent: gateway
summary: Project rules are confirmed, edited, retired, or declined only by a
  person who may decide in the project using compare-and-set on baseRev. Waiting
  asks citing a rule are accepted only at the current confirmed revision,
  refresh immediately when a rule changes, refuse auto-pick once stale, and open
  at most one rule question at a time after guess decisions unless declined.
sources:
  - docs/state/tla/services/gateway/DecisionTenets.tla
  - crates/nessa-conversation-core/src/project_rules.rs
  - crates/nessa-conversation/src/application/service/reviewing/project_rules.rs
  - crates/nessa-conversation/src/application/service/reviewing/settle.rs
  - crates/nessa-conversation/src/application/service/tools/agent_tools.rs
  - crates/nessa-conversation/src/application/access_policy.rs
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar
  - crates/nessa-conversation-stores/src/infrastructure/schema.sql
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - design/features/agents/project-rules.md
sourceRevision: "be9d4464507da71b8c7e12338b7691d506794e26"
diagramLinks: {}
model:
  spec: tla/services/gateway/DecisionTenets.tla
  config: tla/services/gateway/DecisionTenets.cfg
modelCheck:
  sourceRevision: "c895d1dd52a5385dbc31e6fd4858906a6745e854"
  checker: tlc-1.7.4
  date: 2026-12-21T08:29:57.618Z
  config: tla/services/gateway/DecisionTenets.cfg
  modelDigest: 799bb639b8458c517477c600b5d4be6215bf17b266c0deb0cfe6563e13fe60c3
  states: 409
  held:
    - TypeOK
    - ConfirmedOnlyByPerson
    - AcceptedBasisWasCurrent
    - ShownTenetIsCurrent
    - OneQuestionAtATime
    - QuestionsFollowGuesses
    - NoLostEdit
    - NoQuestionAfterDecline
    - NoAutoOnChangedTenet
  broke: []
  unchecked: []
---
# Project rules and rule questions

A project rule is a short statement agents follow without asking. Product copy
and APIs always say "rule" and "Make it a rule" (the formal model file keeps the
name `DecisionTenets`).

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Confirmed: projects.changeRule(confirm, person) / rev = 1
    Confirmed --> Confirmed: projects.changeRule(edit, person, baseRev == rev) / rev += 1
    Confirmed --> Retired: projects.changeRule(retire, person, baseRev == rev)
    None --> Declined: rule question "Ask me each time" or projects.changeRule(decline)
    Confirmed --> Declined: projects.changeRule(decline, person, baseRev == rev)
```

A person's own rules for all projects follow the same transitions under the
reserved project identifier `all`, in that person's scope. Only that person
changes them, and they are never proposed or asked about. They hold beside the
project's own rules wherever that person owns the project, and a change
refreshes their waiting asks in every project.

## Who owns what

- **Rule records, history, proposals, and rule-question rows**: `project_rules`,
  `project_rule_history`, `project_rule_proposals`, and `project_rule_questions`
  in `crates/nessa-conversation-stores/src/infrastructure/schema.sql` (`metadata.sqlite3`),
  never copying a person's private `owner_decisions.reason` into shared rule
  tables.
- **Pure transitions, basis staleness, and rule-question eligibility**:
  `crates/nessa-conversation-core/src/project_rules.rs` (checked with Kani).
- **Authorization for `projects.changeRule` and `decision.settle`**: Cedar policies in
  `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/decisions.cedar`.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `ConfirmedOnlyByPerson` | Only a person who may decide in the project may confirm or edit a rule; the helper never commits a rule. |
| `AcceptedBasisWasCurrent` | An ask citing a rule is accepted only when that rule is confirmed at the exact cited revision. |
| `ShownTenetIsCurrent` | The displayed basis status on a waiting ask stays current if and only if the cited rule is still confirmed at that revision. |
| `OneQuestionAtATime` | At most one rule question is open in a project at any time. |
| `QuestionsFollowGuesses` | Rule questions open only after decisions settled with a guess assumption, at most one per settled guess decision. |
| `NoLostEdit` | Edits and proposal confirmations use compare-and-set on `baseRev` so stale updates never overwrite newer revisions. |
| `NoQuestionAfterDecline` | Once a person declines a rule ("Ask me each time"), no further rule question opens for it. |
| `NoAutoOnChangedTenet` | Auto-pick never settles a waiting ask once a cited rule has changed or been retired. |

The negative controls are in
[decision-tenets.mjs](../../../../scripts/state-docs/probes/decision-tenets.mjs).
