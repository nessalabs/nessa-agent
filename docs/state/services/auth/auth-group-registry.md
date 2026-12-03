---
id: auth-group-registry
title: Change an organization's groups
kind: statechart
status: proposed
parent: auth
summary: Groups nest under one root group per organization. A change is checked
  against the whole registry before it is saved, a group that owns work is never
  deleted, an admin never changes their own membership, and two edits made from
  the same revision cannot both apply.
sources:
  - docs/state/tla/services/auth/GroupRegistry.tla
  - crates/nessa-auth/src/domain/owner.rs
diagramLinks: {}
model:
  spec: tla/services/auth/GroupRegistry.tla
  config: tla/services/auth/GroupRegistry.cfg
  steps:
    Init: G1 and G3 sit under the root, G2 under G1, and G2 owns a channel.
    AddMember: An admin adds someone to G3, never themselves.
    MoveGroup: A group gets a new parent unless that makes a cycle or passes the
      depth cap.
    DeleteGroup: A group is deleted only when it owns nothing and has no children.
    BeginEdit: An admin edit reads the registry revision.
    CommitEdit: The edit applies only if the revision has not moved.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T16:44:09.791Z
  config: tla/services/auth/GroupRegistry.cfg
  modelDigest: 66d6f9f48d51acf30816e495270bb5b93f8f1494c2ecc130c42dc95240b3d12f
  states: 460
  held:
    - TypeOK
    - RootAlways
    - Acyclic
    - DepthCapped
    - OwnedByLiveOwner
    - NoSelfMembership
    - NoLostEdit
  broke: []
  unchecked: []
---
# Change an organization's groups

The auth registry owns every group in an organization: its parent, its members and whether it is live. Each organization has one root group that is never moved or deleted. Every change is checked against the whole registry, goes through the registry's admission write fence, bumps the registry revision and records its cause and initiator.

This is the phase 0 model for [Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68). How a person reaches group-owned work is [Reach work owned by a group](auth-group-access.md).

## Planned behavior

```mermaid
stateDiagram-v2
    [*] --> Current
    Current --> Current: valid change saved, revision goes up
    Current --> Refused: cycle, depth over the cap, owned or parent group deleted, admin edits own membership
    Current --> Conflict: edit made from an older revision
    Refused --> Current: nothing changed
    Conflict --> Current: revision_conflict, nothing changed
```

| Step | What happens |
| --- | --- |
| Add a member | An org admin adds a membership to a group. An admin never changes their own membership, so the admin role never becomes content access. |
| Move a group | Refused if it would make a cycle or a chain deeper than the cap. |
| Delete a group | Refused while it owns work or has child groups. Work is moved first with `owner.transfer`. |
| Concurrent edits | Two edits made from the same revision cannot both apply. The second gets `revision_conflict`. |

## Rules

- `RootAlways`: the root group exists and has no parent.
- `Acyclic` and `DepthCapped`: every group reaches the root within the depth cap.
- `OwnedByLiveOwner`: a group that owns work is never deleted.
- `NoSelfMembership`: an admin never changes their own membership.
- `NoLostEdit`: two edits from the same revision never both apply.

## Negative controls

`scripts/state-docs/probes/group-access.mjs` removes one guard at a time, and each must break its rule: delete the group that owns the channel, skip the cycle check, skip the depth cap, let an admin add themselves, and let both edits apply.
