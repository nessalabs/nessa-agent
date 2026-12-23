# What the owner's phone may do on their gateway

## User intent

The owner pairs their own phone so it reads and drives their current and
future chats and their tasks, and nothing more. The phone is the owner only
while every fact of its pairing still names the same person, organization,
membership, gateway and receiver, and only inside that organization. It may
list, read, start and drive chats, see which agents are configured, and
follow, open, create, move, hand off, edit and comment on the owner's tasks;
it may not run the gateway's administration or a task board's (its source,
sync, GitHub reads and helpers, or linking an existing task to an outside
issue), link files from the owner's computer,
start a chat in a looser mode than Ask, or remember a permission answer.

Sources, each quoted where a rule below rests on it:

- [ADR 811, owner phone authorization](../../../docs/adr/todo/811-owner-phone-authorization.md):
  "The purpose Cedar policy consumes published method/action facts and
  default-denies ancillary administration; it also preserves configured Ask
  approval and refuses owner-local path links." "Current signed purpose and
  original receiver holding admit a first-party reader only after the
  canonical linkage policy passes." "A phone `conversation.answer` may be one
  shot. Remembering a permission rule [...] is a separate purpose decision,
  `conversation.remember`, and this purpose forbids it."
- [Access grants](../../../docs/design/access-grants.md), "Owner phone
  (#811)": the phone reads and manages the owner's current and future
  conversations.
- [#2161, an owner's phone can read and change its owner's tasks](https://github.com/nessalabs/nessa-agent/issues/2161):
  "Permit, for the owner phone only and under the action each method
  publishes (`conversation.write`), exactly the methods the app calls:
  `issue.subscribe`, `issue.unsubscribe`, `issue.page`, `issue.read`,
  `issue.create`, `issue.setStatus`, `issue.handOff` [...], `issue.update`,
  `issue.comment`." "The administration of a task board (`issue.setSource`,
  `issue.sync`, `issue.linkExternal`, `issue.readGithub`, `issue.readSource`,
  `issue.setHelper`) and the methods the app does not call (`issue.list`,
  `issue.readText`) stay refused." The action each publishes is now `issues.read`
  or `issues.change`.

## Observations and assumptions

- The evaluator hands Cedar raw facts (the phone's credential, the signed
  purpose and the remembered receiver) and the method's published action;
  these rules hold for those facts as read. Whether the phone may act on one
  particular chat is the shared conversation access policy's, not this one's.
- The paired and receiver epochs reach Cedar as strings, so the full `u64`
  progress is kept as data; whether the receiver still holds the pairing,
  and its epoch, are settled by the receiver join before this policy is asked,
  so no rule compares epochs.
- Nothing permits `conversation.remember`, so dropping the forbid
  `owner-phone.remember` changes no answer today; ADR 811 states the refusal
  (":79 Cedar forbid `owner-phone.remember`"). The table pins it as the one
  accepted survivor.
- The table starts from the attributes the evaluator's one mapping
  (`phone`, which `evaluate` uses) makes from a really paired phone's facts
  (`owner_phone_test_support::fixture`), and changes single attributes for
  the broken rows, because a signed purpose cannot be built with one fact
  wrong. The Cedar principal is read from that same `credential` attribute,
  so the two cannot disagree. Which fact feeds which attribute is checked
  through `evaluate` by `owner_phone_policy.rs` (receiver fields, a bootstrap
  context in place of the delegated one, another gateway), not by the table.
- Rows expect allow or deny, because that is all the product reads:
  `OwnerPhoneReader` refuses any deny the same way, whatever rule made it.
  Each method's published action comes from `action_for_method`, the
  protocol's own map, except in the rows that pair a method with a wrong one
  on purpose. Every method the policy lists has a row.
- Mutants are per policy, per `when` clause, per top-level operand and per
  string member of a set. Dropping a `context has` guard does not build
  under strict validation; the table pins those eleven as not building.
- Which methods the phone may call beyond chats, reads, its session, the
  agent list and tasks is not in a source above: rows D1 to D3 hold the
  policy's answer until they are signed.
- Whether the phone may act on one particular task is the issues handler's,
  not this policy's: it reads the phone as its owner (the credential's
  principal, which OPHONE-001 holds equal to the purpose's owner) and asks
  the issues board policy, the Ask-only creation check for a lead thread it
  starts, and the conversation viewer check for a lead thread it names, as it
  does for the owner's own desktop.
- `issue.page` is answered by the feed `issue.subscribe` opened, and that
  feed asks this policy about `issue.subscribe`, not `issue.page`, before each
  page it reads; the rule lists `issue.page` as #2161 asks, and a phone that
  loses `issue.subscribe` loses its pages with it. The feed sends
  `issue.changed`, `issue.counts` and `issue.subscriptionEnded` under
  `issue.subscribe`'s admission. It sends `issue.sourceChanged` only to a
  session this policy (and the grant) admits to `issue.readSource`, and
  `issue.githubChanged` only to one admitted to `issue.readGithub`, so a
  phone's feed carries neither while those methods stay refused. Task cards
  still carry each task's own outside references (`external`, `mirrorOf`),
  as on the desktop; the source, its sync state and what GitHub says about a
  linked issue are what stay with `issue.readSource` and `issue.readGithub`. Each of the
  two events asks its method's admission and the issues handler's board
  access for that method directly; every other event the feed sends goes
  under the feed's own `issue.subscribe` admission.
- A thread the phone names as a task's lead is checked by the shared
  conversation access policy for the phone's owner in the default app
  namespace, as for the desktop. An owner phone's session is always in the
  default namespace: only an app credential's session
  (`AuthenticateAppSession`) carries another.
- This policy does not name boards. The issues handler admits a board for
  the person the phone acts as, so a group board is decided for the phone
  as it is for its owner; no phone test covers a group board. A project
  another person shares with the owner is reached by the phone as by the
  owner's desktop: read under a Read share, commented on under a Comment
  share, and sent that project's source or GitHub changes only if the issues
  handler's board access for `issue.readSource` or `issue.readGithub` reaches
  it, which a share does not. The feed half is tested for a
  desktop session; no phone test covers a shared project.
- A feed of every project sends the phone `issue.counts` as well, under
  `issue.subscribe`'s admission, as it does the owner's desktop.
- A task the phone creates may carry the outside references
  (`external`) that `issue.create` takes, as a task the owner's desktop
  creates may. That is part of creating a task, not the board administration
  `issue.linkExternal` stands for, which links a task that already exists;
  the phone does not call it, so it stays refused.
- What the phone changes is recorded as its owner's, as on the desktop;
  only a comment names the credential that wrote it.

## Requirements

- **OPHONE-001**: A phone acts only while its credential and its signed purpose agree on owner, organization, membership, gateway and credential, its remembered receiver is the purpose's and agrees on owner, organization and credential and is active, the purpose names this gateway, and the gateway is in the purpose's organization.
  Required scenarios: current-linkage, broken-linkage, inactive-receiver, foreign-organization
- **OPHONE-002**: Besides the task methods OPHONE-004 lists, a phone calls only the chat, chat-reading, session and agent list methods, each under the action its method publishes; administration and a method under another action are refused, listing and making projects follow rows D1 and D2, and the gateway's health and reach and the agent list's subscription follow D3.
  Required scenarios: chat-methods, read-methods, session-and-agents, administration-refused
- **OPHONE-003**: A chat a phone starts runs in Ask, as asked or by default; a phone's message links no file from the owner's computer; a phone never remembers a permission answer.
  Required scenarios: starts-in-ask, no-linked-files, never-remembers
- **OPHONE-004**: A phone follows, opens, creates, moves, hands off, edits and comments on its owner's tasks (`issue.subscribe`, `issue.unsubscribe`, `issue.page`, `issue.read`, `issue.create`, `issue.setStatus`, `issue.handOff`, `issue.update`, `issue.comment`), each under the action its method publishes; every other task method, and a task method under another action, is refused.
  Required scenarios: tasks, task-administration-refused

## Expected outcomes

Rows no source above decides, held at the policy's answer and waiting for
Saurav's sign-off.

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| D1 | the owner's phone | `channel.list` | the owner's gateway | `projects.read` | nothing | allowed (`owner-phone.channel-list`) | the policy's comment only | no |
| D2 | the owner's phone | `channel.create` | the owner's gateway | its published action | nothing | refused: a project names a folder on the owner's computer | the policy's comment only | no |
| D3 | the owner's phone | `server.health`, `server.reach`, `agents.follow` | the owner's gateway | `machines.read` for the first two, `agents.read` for the last | nothing | allowed (`owner-phone.configured-runtimes`) | the policy only | no |

## Plan

- [x] `policy-table` Table tests over `CedarOwnerPhonePolicyEvaluator::from_sources`,
  one per scenario, starting from a paired phone's real attributes, and a mutation test that every mutant but the dropped `owner-phone.remember` breaks a row or does not build.

## Verification

- `crates/nessa-conversation-stores/tests/conversation/owner_phone_table.rs`.
- `crates/nessa-gateway/tests/conversation/owner_phone_tasks.rs`: a paired
  phone's task requests through the request admission and the issues
  handler, on its owner's board, refused on another person's board, and
  refused for the methods it is not listed for; a lead it names is admitted
  when it is the owner's thread and refused when it is another person's, a
  lead it releases is gone, and a lead it starts is refused in an Auto
  project and started in an Ask one, from `issue.create` and
  `issue.handOff` alike.
- `crates/nessa-gateway/tests/product/socket/subscriptions/issues.rs`: a
  phone's live feed carries its owner's task changes and neither the
  project's source nor its GitHub changes, which the owner's feed carries; a
  feed of a project shared by someone else carries neither; a phone's
  feed ends `forbidden` once this policy stops admitting `issue.subscribe`,
  and ends `temporarily_unavailable` when this policy cannot answer for
  `issue.readSource`.
