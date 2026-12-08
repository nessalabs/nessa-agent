# Changing an organization's groups

## User intent

An organization's admins arrange its people into groups (teams) under one
root group. Two admins changing the groups at the same moment never overwrite
each other, the root and a group that still has groups under it stay, and an
admin can put anyone in a group, themselves included, and take them out.

Source: [Change an organization's groups](../../../docs/state/services/auth/auth-group-registry.md):

- "two edits made from the same revision cannot both apply [...] The second
  gets `revision_conflict` with the revision now" (Concurrent edits row, rule
  `NoLostEdit`).
- "`group.delete` Refused for the root, while the group has child groups, and
  while any store says it owns work" (rule `RootAlways`).
- "an admin can put anyone in a group, themselves included" (summary), and
  "`group.list`, `group.members` An org admin [...] reads the live groups, root
  first, and one group's direct members".

## Observations and assumptions

- Each person in a story signs in with their own credential (the eval
  core's people). A local gateway takes no admin other than its owner, so two
  admins need a hosted world; until then two edits from the owner's one
  client, sent together from the same revision, hold the same rule.
- A person in a team is offered that team as an owner of new work
  (`channels.ownerChoices`); that offer is how the person sees the change.
- A group that owns work (a channel) is `groupDelete`'s case and needs a
  second person; it is not in these stories yet.

## Requirements

- **GROUP-001**: Two changes to the groups made from the same revision: exactly one is saved, and the other is refused `revision_conflict` naming the revision now.
  Required scenarios: two-admins-one-revision, two-edits-one-revision
  Tier: pr
- **GROUP-002**: The root group and a group with groups under it are never deleted; a group with nothing under it and owning nothing is, and the groups list is back to what it was.
  Required scenarios: root-and-parent-kept, empty-groups-deleted
  Tier: pr
- **GROUP-003**: An admin puts a person in a group, themselves included, and the group lists them and offers itself to them; the admin takes them out and the offer is gone.
  Required scenarios: people-in-and-out, admin-puts-self-in
  Tier: pr

## Plan

- [ ] `eval` `verification/eval/enterprise/stories/groups-*.ts` replace the
  stress step `groups`; it is deleted once `empty-groups-deleted` runs, which
  needs the conversation service a world starts only with an agent
  (`agent.mock`).
- [ ] `eval` `groupDelete`, `groupRemoval`, `groupChannel` and `groupAsk` move
  in once `people.many` ships.

## Verification

- `verification/eval/enterprise/stories/groups-two-admins.ts` (not reached until `world.hosted`)
- `verification/eval/enterprise/stories/groups-two-edits.ts`
- `verification/eval/enterprise/stories/groups-delete.ts`
- `verification/eval/enterprise/stories/groups-delete-empty.ts` (not reached until `agent.mock`)
- `verification/eval/enterprise/stories/groups-members.ts`
- `verification/eval/enterprise/stories/groups-admin-joins.ts`
- Registry tests: `crates/nessa-auth/src/adapters/local/registry/groups_tests.rs`.
