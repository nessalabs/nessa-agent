---
id: gateway-issue-tree
title: Place an issue under another
kind: statechart
status: proposed
parent: gateway
summary: The issues store keeps parent links a tree at most 8 levels deep,
  and opens a top-level Nessa issue only in a project that takes its issues
  from Nessa. Each rule is checked inside the transaction that writes, so
  two writes at once cannot both pass on what they read before.
sources:
  - docs/state/tla/services/gateway/IssueTree.tla
  - crates/nessa-issues/src/domain/issue.rs
  - crates/nessa-issues/src/application/service.rs
  - crates/nessa-issues/src/infrastructure/store.rs
  - crates/nessa-issues/src/infrastructure/issues.sql
diagramLinks: {}
model:
  spec: tla/services/gateway/IssueTree.tla
  config: tla/services/gateway/IssueTree.cfg
---
# Place an issue under another

An issue can be part of a bigger one: its parent. A person sets the parent
with `issues.update` or opens an issue under one with `issues.create`; a lead
thread opens one under the issue it leads with `split_issue`. The issues
store owns the links, and keeps three rules:

- **No loop.** An issue is never above itself.
- **At most 8 levels.** Counting from the top, no issue sits deeper than 8.
  Moving an issue moves everything under it, so the check is the new
  parent's depth, plus one, plus how many levels hang under the moved issue.
  Checking the parent's depth alone lets an issue with 6 levels under it go
  under one at depth 4, and its lowest issue lands at 11.
- **One projects.** A parent is in the same project.

A fourth rule comes from where the project takes its issues from. In a
project that takes them from GitHub, every top-level issue is a mirror of a
GitHub issue: a person cannot open a top-level Nessa issue there
(`project_issues_external`). Issues under a mirror, a split's child among
them, are Nessa's and allowed.

## Every check runs inside the write

```mermaid
sequenceDiagram
    participant A as Window A
    participant B as Window B
    participant Store as Issues store
    A->>Store: put 1 under 2, checked on what A read
    B->>Store: put 2 under 1, checked on what B read
    Note over Store: one write transaction at a time
    Store->>Store: A's transaction - walk up from 2, no loop, write
    Store->>Store: B's transaction - walk up from 1, finds 2, refuse
    Store-->>B: issue_parent_cycle
```

Each edit names only its own issue's version, so a check the service makes
before the transaction holds for the links it read, not for the links when
the write lands. Two edits at once could each pass and together make a loop
or a branch too deep. The store takes one write transaction at a time, so a
walk inside the transaction sees every link already committed; a link is
added only when it keeps those links a tree within 8 levels, so they stay one
after every commit. The same holds for the project's source: the create and
split transactions read it again, so a person pointing the project at GitHub
in between is seen. An index on `issues.parent` keeps the walk down a
subtree from reading every issue.

## Bounded rule model

The model has three issues, two writers, and the person, who may point the
project at GitHub once. A writer either sets a parent or opens a top-level
issue, in two steps: the service's check, then the store's write, with the
other writer and the person free to act between them. Depth is capped at one
level here, which is the smallest cap where a subtree can be pushed too deep.
It checks that no issue is above itself, that none sits deeper than the cap,
and that no top-level Nessa issue opened while the project took its issues
from GitHub. It leaves out removing a parent (which cannot break a rule),
projects other than one, and the child a split or a create under a parent
inserts, whose depth rule is the same check and is a test in the plan. It
checks safety on a finite state space only, not the Rust code. The negative
controls are in
[issues-core.mjs](../../../../scripts/state-docs/probes/issues-core.mjs).
