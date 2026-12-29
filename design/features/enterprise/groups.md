# Changing an organization's groups

## User intent

An organization's admins arrange its people into groups (teams) under one
root group. Two admins changing the groups at the same moment never overwrite
each other, the root and a group that still has groups under it stay, and an
admin can put anyone in a group, themselves included, and take them out.
A group that still owns work stays until a person in it takes the work, and a
person moves work only between owners they are in.

Source: [Change an organization's groups](../../../docs/state/services/auth/auth-group-registry.md):

- "two edits made from the same revision cannot both apply [...] The second
  gets `revision_moved` with the revision now" (Concurrent edits row, rule
  `NoLostEdit`).
- "`groups.delete` Refused for the root, while the group has child groups, and
  while any store says it owns work" (rule `RootAlways`).
- "an admin can put anyone in a group, themselves included" (summary), and
  "`groups.list`, `groups.listMembers` An org admin [...] reads the live groups, root
  first, and one group's direct members".
- "`OwnedByLiveOwner`: a group that owns work is never deleted."

Source: [Group access](../../../docs/state/services/auth/auth-group-access.md):

- "The policy checks the actor is in the owner the work leaves and the one it
  goes to" (Give to a group row).
- "a project's issues live on its channel owner's board: an issue or source for
  a channel goes on that owner's board or is refused, so a channel holding
  issues is never moved away from them" (Give to a group row).
- "Reads the closure fresh before each page. The route ends the stream when a
  revision drops the group" (Stream page row, rule `NoAccessAfterRemoval`).
- "A question, approval or decision from a group's turn goes to the person who
  started the turn, never to the group. Cedar decides who a question is for
  (`decision.settle`, with the person it was asked of): the list row, the decisions
  list and the answer a new message gives all ask it, so another member's
  message leaves the question waiting" (Ask row, rule `AskToInitiator`).
- "`sessions.listAll` walks the same owners one catalogue at a time: the
  person's own, then each group in id order" (List and walk row).
- "`OwnerWorkStores` (group delete) and `ChannelWorkStores` (channel transfer)
  have one field per store; a store that did not open is `NotOpened`, which
  answers unavailable" (Where the types hold these rules).

## Observations and assumptions

- Each person in a story signs in with their own credential (the eval
  core's people). A local gateway takes no admin other than its owner, so two
  admins and non-owner hosted admins use `gateway.hosted()`; in `two-edits-one-revision`
  the owner's client and the window's own client race on a local gateway too.
- A person in a team is offered that team as an owner of new work
  (`channels.ownerChoices`); that offer is how the person sees the change.
- A group owns work once a member makes a channel owned by it; the story
  world runs a mock Codex so the gateway has a conversation service.
- A team conversation needs a model payer on the organization (`modelAccounts.setKey`)
  before a turn runs; the story restarts the gateway against a local probe
  endpoint (`NESSA_EGRESS_OPENAI_URL`) so no network call leaves the host.
- Ada is not the organization's owner and not in a second group, so moving
  the team's channel to either is a move to an owner ada is not in; moving it
  to ada herself, from the same team, is the control that the leaving side
  was allowed.
- A chat of ada's in no project moved to the team is work the team owns until
  it is moved back.
- Moving a personal chat or project to or from `"Just you"` runs on a local
  gateway because a hosted gateway refuses personal ownership (`TPROF-006`).

## Requirements

- **GROUP-001**: Two changes to the groups made from the same revision: exactly one is saved, and the other is refused `revision_moved` naming the revision now.
  Required scenarios: two-admins-one-revision, two-edits-one-revision
  Tier: pr
- **GROUP-002**: The root group and a group with groups under it are never deleted; a group with nothing under it and owning nothing is, and the groups list is back to what it was.
  Required scenarios: root-and-parent-kept, empty-groups-deleted
  Tier: pr
- **GROUP-003**: An admin puts a person in a group, themselves included, and the group lists them and offers itself to them; the admin takes them out and the offer is gone. A member who is renamed is listed by the new name, and the revision read with the list is good for the next rename.
  Required scenarios: people-in-and-out, admin-puts-self-in, a-renamed-member
  Tier: pr
- **GROUP-004**: A group that owns a channel is refused `group_owns_resources` and stays listed; once a person in it takes the channel, the channel is theirs and the group is deleted.
  Required scenarios: owns-work-kept
  Tier: pr
- **GROUP-005**: A person moves a group's channel only to an owner they are in (another person or a group they are not in is refused `not_allowed`, and the channel stays the group's), and gives a chat of theirs that is in no project to a group they are in and takes it back.
  Required scenarios: given-only-within, ordinary-chat-given-and-back
  Tier: pr
- **GROUP-006**: A channel a group owns is shared by its members: one makes it and a conversation in it, another lists both, talks in the same conversation, and files issues for the channel on the group's board (filing on their own board is refused `not_allowed`), while a person not in the group lists neither.
  Required scenarios: members-share-channel-and-board
  Tier: pr
- **GROUP-007**: A person taken out of a group loses its work at once: the list they follow starts again without the group's conversation, the view subscription they follow ends, and a message they send next is refused, while a member still in the group goes on.
  Required scenarios: removed-member-loses-live-access
  Tier: pr
- **GROUP-008**: A decision asked in a group conversation belongs to the person who started the turn (their list row and decisions carry it, walking the catalogue reaches the conversation, and another group member sees no ask, cannot pause its auto-pick, and leaves it waiting when they send a message); a question in a person's own chat stays theirs when the chat is given to the group.
  Required scenarios: ask-belongs-to-turn-initiator, ask-stays-with-asker-after-transfer
  Tier: pr
- **GROUP-009**: Deleting an empty team from Settings › Groups while the gateway's issue store did not open is refused ("Try again") and keeps the team; once the store opens again, the same Delete removes the team.
  Required scenarios: offline-issue-store-keeps-team
  Tier: full
- **GROUP-010**: Settings › Groups creates teams (offered by New project only after the person is added), adds and removes people, renames a person against the registry from the team's page and from People, shows team ownership in project Access, refuses deleting a team that owns work with a Move… flow to return it, and deletes the empty team; a non-owner hosted admin manages teams in Settings › Groups the same way.
  Required scenarios: teams-settings-manages-team-and-work, hosted-admin-manages-teams-in-window, teams-preview-layout-focus-and-delete
  Tier: full
- **GROUP-011**: `groups.listMembers` answers each person's role in the organization, the same in every group they are in. Settings › People marks the admins and renames a person at the revision the list was read at. The root group holds everyone and is not a team: Settings › Groups never lists it, finds it or opens it, a group moves out of its parent to **Top level**, the window does not rename the root, and the model keys, profiles and work the root holds are on Settings › Details. **Invite…** in People and **New group…** in Groups are buttons at the end of the title's line, and search below ends where the list does: in Groups it is as wide as the list, in People it stands after the filter.
  Required scenarios: people-shows-admins, people-renames, the-list-leaves-out-everyone, organization-page-holds-what-everyone-shares, actions-sit-beside-the-title-chromium, actions-sit-beside-the-title-webkit
  Tier: pr

## Plan

- [x] `eval` `verification/eval/enterprise/stories/groups-*.ts` replace the
  stress steps `groups` and `groupDelete`, both deleted with receipts in
  `verification/eval/enterprise/replaced.json`. The window's own client
  (`person.app()`) races the owner's in `two-edits-one-revision` and puts its
  person in a group in `admin-puts-self-in`, as `groups` did.
- [x] `eval` `verification/eval/enterprise/stories/groups-*.ts` and
  `teams-*.ts` replace `groupChannel`, `groupRemoval`, `groupAsk`,
  `groupStoreOffline`, and `teams`, all deleted with receipts in
  `verification/eval/enterprise/replaced.json`.

## Verification

- `verification/eval/enterprise/stories/groups-two-admins.ts`
- `verification/eval/enterprise/stories/groups-two-edits.ts`
- `verification/eval/enterprise/stories/groups-delete.ts`
- `verification/eval/enterprise/stories/groups-delete-empty.ts`
- `verification/eval/enterprise/stories/groups-members.ts`
- `verification/eval/enterprise/stories/groups-admin-joins.ts`
- `verification/eval/enterprise/stories/groups-owned-work.ts`
- `verification/eval/enterprise/stories/groups-give-within.ts`
- `verification/eval/enterprise/stories/groups-ordinary-chat.ts`
- `verification/eval/enterprise/stories/groups-channel-shared.ts`
- `verification/eval/enterprise/stories/groups-removal-ends-access.ts`
- `verification/eval/enterprise/stories/groups-ask-for-initiator.ts`
- `verification/eval/enterprise/stories/groups-ask-kept-on-transfer.ts`
- `verification/eval/enterprise/stories/groups-store-offline-refuses-delete.ts`
- `verification/eval/enterprise/stories/teams-settings-lifecycle.ts`
- `verification/eval/enterprise/stories/teams-hosted-admin-settings.ts`
- Registry tests: `crates/nessa-auth-adapters/src/local/registry/groups_tests.rs`.
