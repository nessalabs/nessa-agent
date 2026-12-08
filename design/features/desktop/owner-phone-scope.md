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
- The policy file, `crates/nessa-conversation/src/infrastructure/owner_phone_policy/cedar/policies.cedar`:
  "making a channel names a folder on the owner's machine, which stays the
  desktop's to do, so channel.create is not this purpose."

## Observations and assumptions

- The evaluator hands Cedar raw facts (the phone's credential, the signed
  purpose and the remembered receiver) and the method's published action;
  these rules hold for those facts as read. Whether the phone may act on one
  particular chat is the shared conversation access policy's, not this one's.
- Nothing permits `conversation.remember`, so the forbid
  `owner-phone.remember` changes no answer today. It stays as the written
  decision (ADR 811: "this forbid is that decision today"), and the table
  holds that dropping it is the one mutant no row can catch (row D1).

## Requirements

- **OPHONE-001**: A phone acts only while its credential, its signed purpose and its remembered receiver agree on owner, organization, membership, gateway and credential, the receiver is active, and the gateway is in the purpose's organization.
  Required scenarios: current-linkage, broken-linkage, inactive-receiver, foreign-organization
- **OPHONE-002**: A phone calls only the chat, channel list, native read, session and agent list methods, each under the action its method publishes; administration, making a channel and a method under another action are refused.
  Required scenarios: chat-methods, read-methods, session-and-agents, administration-refused
- **OPHONE-003**: A chat a phone starts runs in Ask, as asked or by default; a phone's message links no file from the owner's computer; a phone never remembers a permission answer.
  Required scenarios: starts-in-ask, no-linked-files, never-remembers

## Expected outcomes

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| D1 | Dropping `owner-phone.remember` while nothing permits remember | no answer changes | ADR 811: the forbid is the standing decision; a permit added later must remove it on purpose |

## Plan

- [x] `policy-table` Table tests over `CedarOwnerPhonePolicyEvaluator::from_sources`,
  one per scenario, and a mutation test that every mutant but D1 breaks a row.

## Verification

- `crates/nessa-conversation/tests/conversation/owner_phone_table.rs`.
