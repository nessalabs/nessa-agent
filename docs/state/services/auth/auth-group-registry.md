---
id: auth-group-registry
title: Change an organization's groups
kind: statechart
status: implemented
sourceRevision: "8fdac35e690cf63bc83772c8fbde3631352d3a63"
parent: auth
summary: Groups nest under one root group per organization. A change is checked
  against the whole registry before it is saved, a group that owns work is never
  deleted, an admin can put anyone in a group, themselves included, two edits
  made from the same revision cannot both apply, and a disabled membership
  reaches no group.
sources:
  - docs/state/tla/services/auth/GroupRegistry.tla
  - crates/nessa-auth/src/domain/group.rs
  - crates/nessa-auth/src/application/group_admin.rs
  - crates/nessa-auth/src/adapters/local/registry/groups.rs
  - crates/nessa-gateway-people/src/groups/changes.rs
  - crates/nessa-gateway-people/src/groups/reads.rs
  - crates/nessa-gateway-people/src/groups/refusals.rs
  - verification/eval/enterprise/stories/groups-two-edits.ts
  - verification/eval/enterprise/stories/groups-delete.ts
  - verification/eval/enterprise/stories/groups-delete-empty.ts
  - verification/eval/enterprise/stories/groups-owned-work.ts
  - verification/eval/enterprise/stories/groups-members.ts
  - verification/eval/enterprise/stories/groups-admin-joins.ts
diagramLinks: {}
model:
  spec: tla/services/auth/GroupRegistry.tla
  config: tla/services/auth/GroupRegistry.cfg
  steps:
    Init: G1 sits under the root with P in it, G2 under G1 owns a channel, and G3 is
      not made yet.
    BeginEdit: An admin edit reads the registry revision.
    CreateGroup: A group is made under a live group.
    MoveGroup: A group gets a new parent unless that makes a cycle or passes the
      depth cap.
    DeleteGroup: A group is deleted only when it owns nothing and has no children,
      and its members leave it.
    AddMember: An admin puts someone in a group, themselves included.
    RemoveMember: An admin takes someone out of a group, themselves included.
    Abandon: An edit that was refused changes nothing.
    DisableMembership: A disabled membership reaches no group.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-03T20:52:18.351Z
  config: tla/services/auth/GroupRegistry.cfg
  modelDigest: a0401a5ca6e3d6367e0c2a432e83dbc30543f4ff169891a41b1dae710bb5b24d
  states: 796
  held:
    - TypeOK
    - RootAlways
    - Acyclic
    - DepthCapped
    - ParentLive
    - OwnedByLiveOwner
    - MembersOnlyInLiveGroups
    - ClosureHoldsAncestors
    - DisabledHasNoClosure
    - NoLostEdit
  broke: []
  unchecked: []
---
# Change an organization's groups

The auth registry owns every group in an organization: its parent, its members and whether it is live. Each organization has one root group, made with the organization and never moved or deleted. A change names the registry revision the admin read, waits for the registry's admission write fence, is checked against the whole tree, bumps the registry revision and is saved with its cause and initiator. `closure(organization, principal)` is the one read of who is in which group.

This implements phase 1 of [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68). How a person reaches group-owned work is [Reach work owned by a group](auth-group-access.md), which phase 4 builds on this closure.

## Behavior

```mermaid
stateDiagram-v2
    [*] --> Current
    Current --> Fenced: admin change naming revision N
    Fenced --> Current: revision moved, revision_moved, nothing changed
    Fenced --> Current: cycle, depth over 8, root, children or owned work, refused, nothing changed
    Fenced --> Current: whole tree valid, saved with its transition, revision N + 1
```

| Step | What happens |
| --- | --- |
| `groups.list`, `groups.listMembers` | An org admin (Cedar `organization.manage`) reads the live groups, root first, and one group's direct members at one revision. Each member carries their role in the organization, which is the same in every group. |
| `groups.create`, `groups.rename`, `groups.move` | Saved when the revision is current and every group still reaches the root within 8 groups, with no cycle and a live parent. |
| `groups.delete` | Refused for the root, while the group has child groups, and while any store says it owns work (`GroupResources`, asked under the write fence). Its members leave it and its id is never reused. |
| `groups.addMember`, `groups.removeMember` | An org admin (Cedar `organization.manage`) puts any active membership in a group, their own included, or takes it out. An admin owns the organization's groups, so joining a team is an admin change like any other: a lone admin can put themselves in a team to give it work. |
| Concurrent edits | Two edits made from the same revision cannot both apply. The second gets `revision_moved` with the revision now. |
| Disabled membership | `closure` answers `InactiveMembership`: it reaches no group, without a group change. |

## Rules

- `RootAlways`: the root group is live, has no parent, and every active membership's closure holds it.
- `Acyclic`, `DepthCapped` and `ParentLive`: every live group reaches the root through live parents within the depth cap.
- `OwnedByLiveOwner`: a group that owns work is never deleted.
- `MembersOnlyInLiveGroups`: a deleted group keeps no members.
- `ClosureHoldsAncestors`: a closure holds every group above each group in it.
- `DisabledHasNoClosure`: a disabled membership reaches no group.
- `NoLostEdit`: an edit never applies over a revision it did not read.

## Verification

- The model: `GroupRegistry.tla`, 7 negative controls in `scripts/state-docs/probes/group-access.mjs` (delete the owned group, skip the cycle check, skip the depth cap, let an admin add themselves, apply an edit from an older revision, keep a deleted group's members, give a disabled membership its groups).
- The tree rules: `crates/nessa-auth/src/domain/group_tests.rs` applies every sequence of up to three changes over a small tree and checks the whole tree and the closure after each.
- Cedar: `group.changeMember` allows another person's membership and denies the admin's own or a change asked without the facts (`cedar/evaluator_tests.rs`).
- The registry: `registry/groups_tests.rs` (revision conflict, reopen, the people a membership change is about through the window, owned and parent deletes, closure, the write fence, schema conversion, before and after kept in each transition, a stored cycle or history that does not add up refused on open).
- The wire: `crates/nessa-gateway/tests/product/groups.rs`, `crates/nessa-gateway-people/tests/groups.rs` and the evaluation stories GROUP-001 to 011.
