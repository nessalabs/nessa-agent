# Who resets a chat's sandbox, and where it reaches out

## User intent

A team chat runs its turns in an organization sandbox. Only someone in the
chat's owner resets that sandbox, and never once the chat is deleted. A
sandbox reaches only the hosts its organization lists for it by default or
through a connector, and nothing once its chat is deleted.

Source: the enterprise contracts, section 14.2 (`docs/design/logical-gateway/enterprise-contracts.md`):
`EgressHost` "where origin is `"default"` or `"connector"`", and the two
policies P2-6 added there, `sandbox.reset` ("principal in resource.owner [...]
!resource.deleted") and `sandbox.egress`. A reset while a turn runs is refused
in Rust (`turn_running`), not by Cedar.

## Observations and assumptions

- The policy is
  `crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/sandboxes.cedar`,
  in the conversation access bundle. Which hosts are listed and with which
  origin is the egress allow list's to read; Cedar is handed the origin.
- These rules hold for a person-owned chat in the table; a team-owned chat is
  reached through the person's team closure, as `ownership.cedar` does.

## Requirements

- **SBXACC-001**: Only someone in a chat's owner resets its sandbox, in the chat's organization, and never once the chat is deleted.
  Required scenarios: owner-resets, nobody-else-resets
- **SBXACC-002**: A sandbox reaches a host only when its organization lists it by default or through a connector, and only while its chat is not deleted.
  Required scenarios: listed-host-reached, unlisted-host-refused, isolated-sandbox-egress-and-tokens

## Plan

- [x] `policy-table` Table tests over `CedarConversationAccessPolicy::from_sources`
  with `sandboxes.cedar` mutated (`nessa-policy-table`).
- [x] `eval` `sandboxTurn`, `sandboxLifecycle`, and `sandboxEgress` moved to
  `verification/eval/enterprise/stories/`.

## Verification

- `crates/nessa-conversation-stores/tests/conversation/sandboxes_policy.rs`
- `verification/eval/enterprise/stories/sandbox-egress-isolation.ts`
