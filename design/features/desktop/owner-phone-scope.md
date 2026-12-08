# What the owner's phone may do on their gateway

## User intent

The owner pairs their own phone so it reads and drives their current and
future chats, and nothing more. The phone is the owner only while every fact
of its pairing still names the same person, organization, membership,
gateway and receiver, and only inside that organization. It may list, read,
start and drive chats and see which agents are configured; it may not run
the gateway's administration, link files from the owner's computer, start a
chat in a looser mode than Ask, or remember a permission answer.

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
  under strict validation; the table pins those nine as not building.
- Which methods the phone may call beyond chats, reads, its session and the
  agent list is not in a source above: rows D1 to D3 hold the policy's
  answer until they are signed.

## Requirements

- **OPHONE-001**: A phone acts only while its credential and its signed purpose agree on owner, organization, membership, gateway and credential, its remembered receiver is the purpose's and agrees on owner, organization and credential and is active, the purpose names this gateway, and the gateway is in the purpose's organization.
  Required scenarios: current-linkage, broken-linkage, inactive-receiver, foreign-organization
- **OPHONE-002**: A phone calls only the chat, chat-reading, session and agent list methods, each under the action its method publishes; administration and a method under another action are refused, listing and making projects follow rows D1 and D2, and the gateway's health and reach and the agent list's subscription follow D3.
  Required scenarios: chat-methods, read-methods, session-and-agents, administration-refused
- **OPHONE-003**: A chat a phone starts runs in Ask, as asked or by default; a phone's message links no file from the owner's computer; a phone never remembers a permission answer.
  Required scenarios: starts-in-ask, no-linked-files, never-remembers

## Expected outcomes

Rows no source above decides, held at the policy's answer and waiting for
Saurav's sign-off.

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| D1 | the owner's phone | `channel.list` | the owner's gateway | `conversation.write` | nothing | allowed (`owner-phone.channel-list`) | the policy's comment only | no |
| D2 | the owner's phone | `channel.create` | the owner's gateway | its published action | nothing | refused: a project names a folder on the owner's computer | the policy's comment only | no |
| D3 | the owner's phone | `server.health`, `server.reach`, `agents.subscribe`, `agents.unsubscribe` | the owner's gateway | `server.read` | nothing | allowed (`owner-phone.configured-runtimes`) | the policy only | no |

## Plan

- [x] `policy-table` Table tests over `CedarOwnerPhonePolicyEvaluator::from_sources`,
  one per scenario, starting from a paired phone's real attributes, and a mutation test that every mutant but the dropped `owner-phone.remember` breaks a row or does not build.

## Verification

- `crates/nessa-conversation/tests/conversation/owner_phone_table.rs`.
