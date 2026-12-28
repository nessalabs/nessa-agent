# Sharing a chat or project with a person or a team

## User intent

Someone in the team that owns a chat or a project lets one person, or one
other team, in the same organization reach it without moving it: to read it,
to read and comment, or to read, comment and use it, until an optional end
time. A share is the owner's. It never lets its holder share on, move, delete
or change the work, and it ends the moment it is stopped, its end passes, or
its holder stops being a member. A shared chat is driven only while its agent
runs on an API key, so a teammate never prompts on someone else's
subscription.

Sources, each quoted where a rule below rests on it:

- [Share work with a person or another team](../../../docs/state/services/auth/auth-resource-shares.md)
  (enterprise piece 1, phase 8): the Share, Revoke and "What a share never
  allows" rows, "What phase 8B builds", and the rules `NoAccessAfterShareEnds`,
  `RoleRespected`, `SharedByOwner`, `AskToInitiator`.
- Saurav's decision on use, recorded there: "If the agent of a chat is signed
  in with its owner's personal subscription, a share of it allows read and
  comment only: `drive` is refused unless the chat's agent runs on an API key".
- [Access grants](../../../docs/design/access-grants.md): `grants.set`,
  `.unshare` and `.shares` are the owner's, admitted through `shares.cedar`
  (row G-share: "Cedar permits"), for a paired reader of theirs.

## Observations and assumptions

- The policy is `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/shares.cedar`.
  The rows that reach a chat, the person's teams and whether they are a
  member now are read by the evaluator and handed to Cedar; these rules hold
  for those facts as read, not for how they are read.
- A role is a capability set: read is `read`, comment adds `comment`, use adds
  `drive`. So every share reads.
- Rows D1 to D9 in the table below were cases no source above decided. They
  were decided on 2026-12-08 for Saurav by delegation, and each kept the
  policy's answer. The table tests hold D1, D2's start and D6 to D12; D3 to
  D5 are read from the rule text, since no test can set up their case yet.
- A share never reaches further than ownership does: every owner rule holds
  the app namespace, so a share does too, and the organization is the hard
  boundary.

## Requirements

- **SHARE-001**: Only someone in a chat's or project's owner shares it, lists its shares or takes one away, and never with themselves; a person it is shared with does none of these; a deleted chat takes no new share and its old shares can still be taken away.
  Required scenarios: owner-shares, sharee-cannot-share, deleted-chat
- **SHARE-002**: A share lets the person or team it names read the chat and its outputs while it lasts: not after its end time, not once the chat is deleted, not for anyone outside the organization, and never to act as the owner.
  Required scenarios: reads-while-it-lasts, nothing-past-reading
- **SHARE-003**: A comment or use share lets its holder comment while it lasts; a read share does not.
  Required scenarios: comment-needs-comment
- **SHARE-004**: A use share drives the chat (send, steer, stop, answer its reviews) only while the chat's agent runs on an API key, and only while it lasts; when what the agent runs on cannot be read, it does not drive.
  Required scenarios: drive-needs-use-and-a-key, use-share-runs-on-team-key-and-bills-recipient
- **SHARE-005**: A question a shared turn asked is answered only by the person who started that turn, while their use share on an API key lasts.
  Required scenarios: answered-by-its-person
- **SHARE-006**: A share reaches only an active member of the organization, whatever it names.
  Required scenarios: former-member-holds-nothing
- **SHARE-007**: A turn a share started calls Nessa's own turn tools on its person's use share on an API key, never on the owner's name, and never the tools only an owner's own turn may call; a turn has no app of its own, since its person's app was checked when the drive that started it was allowed.
  Required scenarios: turn-tools-follow-the-share
- **SHARE-008**: The owner shares a live chat with a reader paired by themselves in their organization that holds `sessions.history` on this gateway, and with no other party.
  Required scenarios: paired-reader-share, shared-chat-follower-window, peer-grant-comment-drive-and-folder, share-dialog-states-focus-and-fit
- **SHARE-009**: Sharing a single issue lets the sharee find its board in `shares.listReceived`, read it while shared, and comment only under a comment share (never editing, listing the board or project, resharing, or self-sharing); sharing its project lets the sharee list and read its issues until the end time passes (`docs/state/services/auth/auth-resource-shares.md`).
  Required scenarios: issue-and-project-shares, shared-work-draft-chat-names-and-feed
- **SHARE-010**: `shares.listSessions` lists only the project chats a share reaches (dropping archived chats and empty for unknown projects); in the sharee's window, Shared with you opens the project read-only with only Chats and Tasks tabs, opens chats read-only, closes its board and shows the ended notice when shares stop, and restores Tasks cleanly when re-shared (`docs/state/services/desktop/workspace/shared-project.md`).
  Required scenarios: shared-project-chats-and-window
- **SHARE-011**: Sharing a conversation from the owner's window via Share… lets the sharee open it under Shared with you as read-only (hiding owner controls), leave recorded comments shown under their registry display name on the owner's window and "You" on their own (never raw principal id), refuses use-share driving on a subscription-backed chat, blocks access after revocation or expiry, and supports Markdown rendering and commenting on a shared issue until revoked (`docs/state/services/auth/auth-resource-shares.md`, `docs/state/services/auth/auth-shared-use-credential.md`, `docs/state/services/auth/auth-person-names.md`).
  Required scenarios: shares-comment-use-and-issue-window

## Expected outcomes

Each row is one question to the checked-in policy. "Today" is what it answers.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| D1 | A person with a read share, signed in under another app namespace of the same organization, reads the chat | refused | decided 2026-12-08 for Saurav by delegation: a share never reaches further than ownership, which holds the app namespace |
| D2 | A shared turn's own tools (`share.turn_tools`) when its person works in another app namespace | allowed: a turn carries no app namespace | decided 2026-12-08 for Saurav by delegation: a turn belongs to its chat; `share.drive` checked the person's app when the turn started (table row: drive from another app is refused) |
| D3 | The owner shares a project (channel) that was deleted | not decided today: a channel carries no deleted fact to Cedar | decided 2026-12-08 for Saurav by delegation: project delete is not built (`docs/design/channels.md`). Intent: a deleted project takes no new share and its old shares can still be taken away; the change that builds delete hands Cedar the fact and adds the row |
| D4 | A read share at the exact millisecond of its end time | refused (`now < end`); tested once the simulated clock (E3) lands | decided 2026-12-08 for Saurav by delegation: the end is exclusive (state page "the end time passes", `ResourceShare.tla` `now < endsAtMs`) |
| D5 | A visitor from a sibling organization reads a chat shared with them | refused by this file (`principal.organization == resource.organization`) | decided 2026-12-08 for Saurav by delegation: this rule keeps the organization boundary; a visitor's read is a new rule beside it in the cross-org `subjects` step, under XSHARE-001's conditions and an organization-qualified principal (XSHARE-004) |
| D6 | A comment share comments on a deleted chat | refused | decided 2026-12-08 for Saurav by delegation: a comment is a write and must not outlast read, which ends at deletion |
| D7 | A use share drives when what the agent runs on cannot be read | refused, unavailable | decided 2026-12-08 for Saurav by delegation: fail closed is 8B's written rule for drive, now in SHARE-004 |
| D8 | The owner shares a chat with a paired device bound to another person of the organization | refused | decided 2026-12-08 for Saurav by delegation: `owner.share` is for the owner's own paired reader; another person is shared with through `shares.set` |
| D9 | The owner takes away a share of a chat in another app namespace than their own | refused | decided 2026-12-08 for Saurav by delegation: same boundary as D1; the owner can still take it away from the chat's own app |
| D10 | A person whose membership ended uses a share that names them directly | refused | phase 8: "Someone whose membership ended holds no share, not even one naming them directly" |
| D11 | A use share on a subscription chat comments | allowed | Saurav's decision: "a share of it allows read and comment only" |
| D12 | The owner answers a question a shared turn asked its person | refused | `AskToInitiator`: "never to the owner or to whoever shared it" |

## Plan

- [x] `policy-table` Table tests over `CedarConversationAccessPolicy::from_sources`
  in `tests/conversation/shares_policy.rs`, one per scenario, and a mutation
  test that every `shares.cedar` mutant breaks at least one row.
- [x] `sign` D1 to D9 decided 2026-12-08 for Saurav by delegation; all keep the policy's answer.
- [x] `eval` `shares-conversation-lifecycle.ts`, `shares-issue-and-project.ts`, `shares-project-window.ts`, `shares-comment-and-use-window.ts`, `shares-use-team-key-and-usage.ts`, `shared-chat-follower-window.ts`, and `peer-grant-and-folder-drive.ts` in `verification/eval/enterprise/stories/` replace `resourceShare`, `issueShare`, `projectShare`, `resourceShareUse`, `sharedChat`, and `peer`.

## Verification

- Table and mutation tests: `crates/nessa-conversation-stores/tests/conversation/shares_policy.rs`.
- Model: `docs/state/tla/services/auth/ResourceShare.tla`, checked against
  Cedar by `every_share_state_answers_as_resource_share_tla_says`.
- Eval stories: `verification/eval/enterprise/stories/shares-conversation-lifecycle.ts`,
  `verification/eval/enterprise/stories/shares-issue-and-project.ts`,
  `verification/eval/enterprise/stories/shares-project-window.ts`,
  `verification/eval/enterprise/stories/shares-comment-and-use-window.ts`,
  `verification/eval/enterprise/stories/shares-use-team-key-and-usage.ts`,
  `verification/eval/enterprise/stories/shared-chat-follower-window.ts`, and
  `verification/eval/enterprise/stories/peer-grant-and-folder-drive.ts`.
