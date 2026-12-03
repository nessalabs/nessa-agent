---
id: auth-group-registry
title: Change an organization's groups
kind: statechart
status: implemented
parent: auth
summary: Groups nest under one root group per organization. A change is checked
  against the whole registry before it is saved, a group that owns work is never
  deleted, an admin never changes their own membership, two edits made from the
  same revision cannot both apply, and a disabled membership reaches no group.
sources:
  - docs/state/tla/services/auth/GroupRegistry.tla
  - crates/nessa-auth/src/domain/group.rs
  - crates/nessa-auth/src/application/group_admin.rs
  - crates/nessa-auth/src/adapters/local/registry/groups.rs
  - crates/nessa-gateway/src/product/groups.rs
  - verification/desktop/scripts/stress-steps/groups.mjs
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
    AddMember: An admin puts someone in a group, never themselves.
    RemoveMember: An admin takes someone out of a group, never themselves.
    Abandon: An edit that was refused changes nothing.
    DisableMembership: A disabled membership reaches no group.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T23:15:38.791Z
  config: tla/services/auth/GroupRegistry.cfg
  modelDigest: 74f08b496ad6894c9539475001990d666a1797f0ac995d080417cc6efb638797
  states: 451
  held:
    - TypeOK
    - RootAlways
    - Acyclic
    - DepthCapped
    - ParentLive
    - OwnedByLiveOwner
    - NoSelfMembership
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
    Fenced --> Current: revision moved, revision_conflict, nothing changed
    Current --> Current: membership change about the admin's own person, Cedar group.changeMember denies, group_self_membership
    Fenced --> Current: cycle, depth over 8, root, children or owned work, refused, nothing changed
    Fenced --> Current: whole tree valid, saved with its transition, revision N + 1
```

| Step | What happens |
| --- | --- |
| `group.list`, `group.members` | An org admin (Cedar `group.manage`) reads the live groups, root first, and one group's direct members at one revision. |
| `group.create`, `group.rename`, `group.move` | Saved when the revision is current and every group still reaches the root within 8 groups, with no cycle and a live parent. |
| `group.delete` | Refused for the root, while the group has child groups, and while any store says it owns work (`GroupResources`, asked under the write fence). Its members leave it and its id is never reused. |
| `group.addMember`, `group.removeMember` | Cedar `group.changeMember` decides, with the people the change is about as facts the registry gives (a surface, the owner's own window, stands for the owner): an admin never changes their own membership. A membership's person never changes, so the facts still hold under the fence. Only an active membership is put in a group. |
| Concurrent edits | Two edits made from the same revision cannot both apply. The second gets `revision_conflict` with the revision now. |
| Disabled membership | `closure` answers `InactiveMembership`: it reaches no group, without a group change. |

## Rules

- `RootAlways`: the root group is live, has no parent, and every active membership's closure holds it.
- `Acyclic`, `DepthCapped` and `ParentLive`: every live group reaches the root through live parents within the depth cap.
- `OwnedByLiveOwner`: a group that owns work is never deleted.
- `NoSelfMembership`: an admin never changes their own membership.
- `MembersOnlyInLiveGroups`: a deleted group keeps no members.
- `ClosureHoldsAncestors`: a closure holds every group above each group in it.
- `DisabledHasNoClosure`: a disabled membership reaches no group.
- `NoLostEdit`: an edit never applies over a revision it did not read.

## Verification

- The model: `GroupRegistry.tla`, 7 negative controls in `scripts/state-docs/probes/group-access.mjs` (delete the owned group, skip the cycle check, skip the depth cap, let an admin add themselves, apply an edit from an older revision, keep a deleted group's members, give a disabled membership its groups).
- The tree rules: `crates/nessa-auth/src/domain/group_tests.rs` applies every sequence of up to three changes over a small tree and checks the whole tree and the closure after each.
- Cedar: `group.changeMember` allows another person's membership and denies the admin's own or a change asked without the facts (`cedar/evaluator_tests.rs`).
- The registry: `registry/groups_tests.rs` (revision conflict, reopen, the people a membership change is about through the window, owned and parent deletes, closure, the write fence, schema conversion, before and after kept in each transition, a stored cycle or history that does not add up refused on open).
- The wire: `crates/nessa-gateway/tests/product/groups.rs` and the `groups` conversation stress step.
