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
- [Access grants](../../../docs/design/access-grants.md): `conversation.share`,
  `.unshare` and `.shares` are the owner's, admitted through `shares.cedar`
  (row G-share: "Cedar permits"), for a paired reader of theirs.

## Observations and assumptions

- The policy is `crates/nessa-conversation/src/infrastructure/access_policy/cedar/shares.cedar`.
  The rows that reach a chat, the person's teams and whether they are a
  member now are read by the evaluator and handed to Cedar; these rules hold
  for those facts as read, not for how they are read.
- A role is a capability set: read is `read`, comment adds `comment`, use adds
  `drive`. So every share reads.
- Rows marked "to sign" in the table below are the places where no source
  above decides the answer, or two sources disagree. The table tests assert
  what the policy does today for D1 and D6 to D12; D2 to D5 are read from the
  rule text, since no test can set up their case yet. A signed row that
  disagrees becomes a change to the policy, not to the row.

## Requirements

- **SHARE-001**: Only someone in a chat's or project's owner shares it, lists its shares or takes one away, and never with themselves; a person it is shared with does none of these; a deleted chat takes no new share and its old shares can still be taken away.
  Required scenarios: owner-shares, sharee-cannot-share, deleted-chat
- **SHARE-002**: A share lets the person or team it names read the chat and its outputs while it lasts: not after its end time, not once the chat is deleted, not for anyone outside the organization, and never to act as the owner.
  Required scenarios: reads-while-it-lasts, nothing-past-reading
- **SHARE-003**: A comment or use share lets its holder comment while it lasts; a read share does not.
  Required scenarios: comment-needs-comment
- **SHARE-004**: A use share drives the chat (send, steer, stop, answer its reviews) only while the chat's agent runs on an API key, and only while it lasts.
  Required scenarios: drive-needs-use-and-a-key
- **SHARE-005**: A question a shared turn asked is answered only by the person who started that turn, while their use share on an API key lasts.
  Required scenarios: answered-by-its-person
- **SHARE-006**: A share reaches only an active member of the organization, whatever it names.
  Required scenarios: former-member-holds-nothing
- **SHARE-007**: A turn a share started calls Nessa's own turn tools on its person's use share on an API key, never on the owner's name, and never the tools only an owner's own turn may call.
  Required scenarios: turn-tools-follow-the-share
- **SHARE-008**: The owner shares a live chat with a reader paired by themselves in their organization that holds `conversation.read` on this gateway, and with no other party.
  Required scenarios: paired-reader-share

## Expected outcomes to sign

Each row is one question to the checked-in policy. "Today" is what it answers.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| D1 | A person with a read share, signed in under another app namespace of the same organization, reads the chat | refused | to sign: no source names app namespaces for shares |
| D2 | A shared turn's own tools (`share.turn_tools`) when its person works in another app namespace | allowed: a turn carries no app namespace, so the rule cannot ask | to sign: same question as D1 |
| D3 | The owner shares a project (channel) that was deleted | not decided here: a channel carries no deleted fact to Cedar | to sign: the chat rule refuses a deleted chat |
| D4 | A read share at the exact millisecond of its end time | refused, read from the rule (`now < end`); no test holds the clock there until the sim clock (E3) | to sign: "until an optional end time" does not say |
| D5 | A visitor from a sibling organization reads a chat shared with them | refused by this file, read from the rule (`principal.organization == resource.organization`) | to sign: cross-org-shares XSHARE-003 says a visitor uses the share, and no Cedar file permits it yet (its `subjects` step is not built); should this rule change, or a new one sit beside it? |
| D6 | A comment share comments on a deleted chat | refused | to sign: "while it lasts" does not name deletion for comment |
| D7 | A use share drives when what the agent runs on cannot be read | refused, unavailable | to sign: fail closed is not written as an intent |
| D8 | The owner shares a chat with a paired device bound to another person of the organization | refused | to sign: G-share says only "Cedar permits" |
| D9 | The owner takes away a share of a chat in another app namespace than their own | refused | to sign: as D1 |
| D10 | A person whose membership ended uses a share that names them directly | refused | phase 8: "Someone whose membership ended holds no share, not even one naming them directly" |
| D11 | A use share on a subscription chat comments | allowed | Saurav's decision: "a share of it allows read and comment only" |
| D12 | The owner answers a question a shared turn asked its person | refused | `AskToInitiator`: "never to the owner or to whoever shared it" |

## Plan

- [x] `policy-table` Table tests over `CedarConversationAccessPolicy::from_sources`
  in `tests/conversation/shares_policy.rs`, one per scenario, and a mutation
  test that every `shares.cedar` mutant breaks at least one row.
- [ ] `sign` Saurav signs D1 to D9; a disagreement changes the policy.
- [x] `stress` `resourceShare` is tagged in
  `verification/eval/rule-coverage/stress-tags.json`. `resourceShareUse` is
  not: its subscription check runs only on Codex, so a held step on another
  agent would credit a scenario it never looked at.

## Verification

- Table and mutation tests: `crates/nessa-conversation/tests/conversation/shares_policy.rs`.
- Model: `docs/state/tla/services/auth/ResourceShare.tla`, checked against
  Cedar by `every_share_state_answers_as_resource_share_tla_says`.
