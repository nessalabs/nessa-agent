# Changing an organization's groups

## User intent

An organization's admins arrange its people into groups (teams) under one
root group. Two admins changing the groups at the same moment never overwrite
each other, the root and a group that still has groups under it stay, and an
admin can put anyone in a group, themselves included, and take them out.
A group that still owns work stays until a person in it takes the work, and a
person moves work only between owners they are in, never giving away their
own Conversations coordinator.

Source: [Change an organization's groups](../../../docs/state/services/auth/auth-group-registry.md):

- "two edits made from the same revision cannot both apply [...] The second
  gets `revision_conflict` with the revision now" (Concurrent edits row, rule
  `NoLostEdit`).
- "`group.delete` Refused for the root, while the group has child groups, and
  while any store says it owns work" (rule `RootAlways`).
- "an admin can put anyone in a group, themselves included" (summary), and
  "`group.list`, `group.members` An org admin [...] reads the live groups, root
  first, and one group's direct members".
- "`OwnedByLiveOwner`: a group that owns work is never deleted."

Source: [Group access](../../../docs/state/services/auth/auth-group-access.md):

- "The policy checks the actor is in the owner the work leaves and the one it
  goes to" and "`owner.transfer` of one conversation is refused
  `invalid_request` [...] for a person's Conversations coordinator, which never
  leaves its person" (Give to a group row).

## Observations and assumptions

- Each person in a story signs in with their own credential (the eval
  core's people). A local gateway takes no admin other than its owner, so two
  admins need a hosted world; until then two edits sent together from the same
  revision by the owner's client and the window's own client, on two sockets,
  hold the same rule.
- A person in a team is offered that team as an owner of new work
  (`channels.ownerChoices`); that offer is how the person sees the change.
- A group owns work once a member makes a channel owned by it; the story
  world runs a mock Codex so the gateway has a conversation service.
- Ada is not the organization's owner and not in a second group, so moving
  the team's channel to either is a move to an owner ada is not in; moving it
  to ada herself, from the same team, is the control that the leaving side
  was allowed.
- An ordinary conversation of ada's moved to the team is the control for the
  coordinator: the same request shape is saved, and the team then owns work
  until it is moved back.
- A person's Conversations coordinator is a conversation in their own default
  channel; it is started before the move is asked so the refusal is about the
  move, not a missing conversation.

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
- **GROUP-004**: A group that owns a channel is refused `group_owns_resources` and stays listed; once a person in it takes the channel, the channel is theirs and the group is deleted.
  Required scenarios: owns-work-kept
  Tier: pr
- **GROUP-005**: A person moves a group's channel only to an owner they are in (another person or a group they are not in is refused `forbidden`, and the channel stays the group's), and their own Conversations coordinator is never given to a group (`invalid_request`) while an ordinary conversation of theirs is.
  Required scenarios: given-only-within, own-coordinator-kept
  Tier: pr

## Plan

- [x] `eval` `verification/eval/enterprise/stories/groups-*.ts` replace the
  stress steps `groups` and `groupDelete`, both deleted with receipts in
  `verification/eval/enterprise/replaced.json`. The window's own client
  (`person.app()`) races the owner's in `two-edits-one-revision` and puts its
  person in a group in `admin-puts-self-in`, as `groups` did.
- [ ] `eval` `groupRemoval`, `groupChannel` and `groupAsk` move in next.

## Verification

- `verification/eval/enterprise/stories/groups-two-admins.ts` (not reached until `world.hosted`)
- `verification/eval/enterprise/stories/groups-two-edits.ts`
- `verification/eval/enterprise/stories/groups-delete.ts`
- `verification/eval/enterprise/stories/groups-delete-empty.ts`
- `verification/eval/enterprise/stories/groups-members.ts`
- `verification/eval/enterprise/stories/groups-admin-joins.ts`
- `verification/eval/enterprise/stories/groups-owned-work.ts`
- `verification/eval/enterprise/stories/groups-give-within.ts`
- `verification/eval/enterprise/stories/groups-own-coordinator.ts`
- Registry tests: `crates/nessa-auth/src/adapters/local/registry/groups_tests.rs`.
