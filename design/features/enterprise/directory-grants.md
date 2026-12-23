# Letting a paired peer use one folder on this computer

## User intent

The owner of this computer gives a paired peer one folder. The peer's turns
read inside it, and write inside it only after the owner allowed that write.
No command runs there until a sandbox boundary exists, and the peer never
shares, revokes or lists folders itself.

Source: [Let a remote agent use one folder on this computer](../../../docs/state/services/gateway/directory-grants.md):

- "Cedar allows it only inside a live grant with `read`" (read and list).
- "Cedar allows the write only" after the owner allowed its review; the page's
  refusals include "count any answer to the write review as approval, a
  peer's among them".
- "Cedar refuses it: `exec` needs an enforced sandbox boundary, which no host
  has yet", and the refusal "admit `exec` without a sandbox boundary".
- "never from a paired session, and a share or revoke only for the caller's
  own pairing [...] Share needs the pairing active; revoke does not, so a
  grant can be taken back from a pairing that already ended."
- The invariants `FileEffectUnderLiveGrant`, `WriteApprovedByOwner` and
  `NoExecOrNativeWhenConstrained`.

## Observations and assumptions

- The policy is
  `crates/nessa-conversation-stores/src/infrastructure/directory_policy/cedar/policy.cedar`,
  plus one policy per command rule of a grant, built from the grant. Whether
  the path is inside the folder, how a review ended and who answered it, and
  whether the caller is a paired session are read by the gateway and handed
  to Cedar; these rules hold for those facts as read.
- The boundary is required in one place, the `directory.exec.requires_boundary`
  forbid. The policies built from a grant's command rules used to require it
  too, so deleting the forbid changed no decision: the mutation table found
  it. The permits built from allow rules no longer repeat the condition. The
  forbids built from deny rules keep it, so a refusal for a missing boundary
  names only `directory.exec.requires_boundary` in the decision record, as
  before.
- Only a live grant holds capabilities: a revoked grant, or none, hands Cedar
  no `read`, `write` or `exec`. The policies used to also test a `live` fact,
  and `directory.manage` tested the operation while `!paired` already refuses
  every peer call; mutating each operand showed neither changed a decision,
  so both are gone.
- The policies built from a grant's command rules are made at run time and
  are not mutated; rows hold each of their conditions (inside the folder, the
  program, the arguments, the owner's answer and approver, the exec
  capability). Their `operation == "exec"` test repeats the program match,
  which no other operation carries.
- Listing grants is allowed to any caller that is not a paired session: the
  route already requires `credential.manage`.

## Requirements

- **DIRGRANT-001**: A peer reads inside its folder only under a live grant that holds read; outside the folder, under a revoked grant or without read, nothing is read.
  Required scenarios: reads-inside-live-grant, nothing-read-outside
- **DIRGRANT-002**: A peer writes inside its folder only under a live grant that holds write, and only after this computer's owner allowed that write's review.
  Required scenarios: owner-allowed-write, write-not-allowed-by-owner
- **DIRGRANT-003**: A command runs in a granted folder only with an enforced sandbox boundary, a command rule of the grant that allows it and the owner's allow; without the boundary it never runs, whatever the rules allow.
  Required scenarios: exec-without-boundary-refused, exec-with-boundary-follows-rules
- **DIRGRANT-004**: Folder grants are shared, revoked and listed only outside a paired session; a share only for the caller's own active pairing, a revoke for the caller's own pairing even after it ended.
  Required scenarios: owner-lists, owner-shares-own-active-pairing, owner-revokes-ended-pairing, paired-session-manages-nothing, not-own-pairing-refused
- **DIRGRANT-005**: Any other tool a peer's turn asks for under a grant, a native file or search tool or a command this gate cannot read as one program with literal arguments, is refused.
  Required scenarios: unbounded-tool-refused

## Expected outcomes

No row needed a decision: every one follows from the source above.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| R1 | A write whose review the peer itself allowed | refused | "count any answer to the write review as approval, a peer's among them" |
| R2 | A command inside the folder, owner-approved, with an allow rule naming it, and no boundary | refused | "admit `exec` without a sandbox boundary" |
| R3 | A revoke of the caller's own pairing that has ended | allowed | "Share needs the pairing active; revoke does not" |

## Plan

- [x] `policy-table` Table tests over the evaluator's `from_sources`, one per
  scenario, and a mutation test that every mutant of `policy.cedar` breaks a
  row (`nessa-policy-table`).
- [ ] `eval` the `peer` step's folder part moves to
  `verification/eval/enterprise/` once `people.many` and `agent.mock` ship.

## Verification

- `crates/nessa-conversation-stores/tests/conversation/directory_policy.rs`
