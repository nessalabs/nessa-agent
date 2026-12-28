# What the owner's phone may do on their gateway

## User intent

The owner pairs their own phone and it is them: whatever they may do in the
desktop app, they may do from the phone. That holds for chats in every approval
mode, changed files, projects, GitHub, tasks, terminals and administration, with
no list of what a phone may call and no switch per phone. The phone is the owner
only while every fact of its pairing still names the same person, organization,
membership, gateway and receiver, and only inside that organization. Removing it
in Devices ends all of it at once.

Sources, each quoted where a rule below rests on it:

- [#3101, a paired phone may do what its owner may do](https://github.com/nessalabs/nessa-agent/issues/3101):
  every paired phone gets everything with pairing, and is connected through Nessa
  Cloud so that it is seamless. This replaces the methods, the Ask-only start,
  the linked files and the remembered answers that
  [ADR 811](../../../docs/adr/todo/811-owner-phone-authorization.md) and
  [#2161](https://github.com/nessalabs/nessa-agent/issues/2161) held back.
- [ADR 811](../../../docs/adr/todo/811-owner-phone-authorization.md): "Current
  signed purpose and original receiver holding admit a first-party reader only
  after the canonical linkage policy passes."

## Observations and assumptions

- The evaluator hands Cedar raw facts: the phone's credential, the signed
  purpose and the remembered receiver. It asks one action, `phone.act`: is this
  phone its owner now. What the owner may do is not this policy's. The gateway's
  policy reads the permissions the phone's credential holds and the membership
  behind it, and the shared conversation access policy, the issues board policy
  and the rest see the owner's principal, as they do for the desktop.
- The permissions a phone holds are every permission its owner holds, written by
  the generator from the same table, so there is no second list to keep. The
  order differs: `sessions.history` comes first, because a pairing's first grant
  is what a paired reader holds too, and the desktop tells a phone from its own
  window by the order.
- The paired and receiver epochs reach Cedar as strings, so the full `u64`
  progress is kept as data; whether the receiver still holds the pairing,
  and its epoch, are settled by the receiver join before this policy is asked,
  so no rule compares epochs.
- The table starts from the attributes the evaluator's one mapping
  (`phone`, which `evaluate` uses) makes from a really paired phone's facts
  (`owner_phone_test_support::fixture`), and changes single attributes for
  the broken rows, because a signed purpose cannot be built with one fact
  wrong. The Cedar principal is read from that same `credential` attribute,
  so the two cannot disagree. Which fact feeds which attribute is checked
  through `evaluate` by `owner_phone_policy.rs` (receiver fields, a bootstrap
  context in place of the delegated one, another gateway), not by the table.
- Rows expect allow or deny, because that is all the product reads.
- A phone paired before this change signed fewer permissions than its pairing
  now gives. The gateway names it among the credentials to make again
  ([AUTHZ-009](../enterprise/access-policy.md)), and it is paired once more.
- A phone holds administration too: people, keys, pairing and removing devices,
  terminals. A phone someone else can unlock is therefore the owner to the
  gateway until it is removed.
- What the phone changes is recorded as its owner's, as on the desktop; a turn
  and a comment also name the credential they came with.

## Requirements

- **OPHONE-001**: A phone acts only while its credential and its signed purpose agree on owner, organization, membership, gateway and credential, its remembered receiver is the purpose's and agrees on owner, organization and credential and is active, the purpose names this gateway, and the gateway is in the purpose's organization.
  Required scenarios: current-linkage, broken-linkage, inactive-receiver, foreign-organization
- **OPHONE-002**: While that holds, a phone is let in wherever its owner is: it starts a chat in any approval mode, its answers can be remembered, and it reads and administers a task board as its owner does. The checks that hold for the owner, such as whose chat a task's lead is and whose board it is, hold for the phone. A phone is no paired device: it shares its owner's chats and folders, and uses what is shared with its owner, while a paired gateway or reader does neither.
  Required scenarios: a-phone-is-no-paired-device, a-phone-shares-its-owners-chats, a-phone-starts-a-chat-in-any-mode, a-phone-is-offered-to-have-its-answer-remembered, a-phone-does-with-its-owners-tasks-what-the-owner-may, a-lead-thread-the-phone-starts-or-names-keeps-its-viewer-checks
- **OPHONE-003**: Whether the phone still is its owner is asked for each request, and one that no longer is gets refused before the handler does anything.
  Required scenarios: a-request-is-refused-before-its-handler-once-the-phone-is-not-its-owner

## Plan

- [x] `one-question` One permit and two forbids in place of the method list, and
  the phone's permissions from its owner's.
- [x] `one-owner-path` `PairedDevices` alone says whether a credential is a paired
  device, and for a phone it says no, so every handler treats it as its owner.

## Verification

- OPHONE-001: `crates/nessa-conversation-stores/tests/conversation/owner_phone_table.rs`,
  where every mutant breaks a row.
- OPHONE-002: `owner_phone_channel.rs`, `owner_phone_remember.rs` and
  `owner_phone_tasks.rs` in `crates/nessa-gateway/tests/conversation/`, with a really
  paired phone through the request admission and the handlers. That a phone holds
  each permission its owner does and that every method asks for one of them:
  `spec_authz_008_phone_holds_what_its_owner_holds` in `owner_phone_policy.rs`, where
  a really paired phone is also asked for as a device. Sharing as the phone:
  `crates/nessa-gateway-people/tests/chat_grants.rs`.
- OPHONE-003: `crates/nessa-server/tests/composition/owner_phone_method_admission.rs`,
  over a native TLS connection. A follow ends in the same way:
  [FOLLOW-026](../gateway/following.md).
