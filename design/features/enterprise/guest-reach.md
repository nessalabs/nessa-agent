# Reaching a teammate's own chat as a guest

## User intent

A person shares a chat on their own gateway with a teammate of their
organization. The teammate reaches it from their own gateway through the
organization: the organization only signs for someone an offer reaches, the
teammate's gateway bridges only for the person who linked it, and once there
the guest calls only what a guest may call, and nothing after their session
ends.

Sources, each quoted where a rule below rests on it:

- [Org attest](../../../docs/state/services/auth/auth-org-attest.md): the steps
  `Offer` ("O keeps it only when K's live registration names that member"),
  `Withdraw` ("The sender withdraws an offer") and `SignFor` ("O signs only
  for an active member whom a live offer from K's registered owner reaches"),
  and the refusal list ("keep and honour an offer from someone who does not
  hold K's registration", "sign for a member no offer reaches").
- [Guest bridge](../../../docs/state/services/auth/auth-guest-bridge.md):
  "L's guest methods and bridges are for the one principal of L that made the
  link [...] a call from any other credential, even one that may manage
  credentials, is refused `not_allowed`".
- [Guest session](../../../docs/state/services/auth/auth-guest-session.md):
  paths only a registry credential can use "are not offered to guests [...]
  the rest are outside the guest method set", and a session that `ended`
  holds nothing.

## Observations and assumptions

- The policies are `offer_policy/cedar/policy.cedar`,
  `cedar/guest_bridge/policies.cedar` and `cedar/guest_call/policies.cedar` in
  `nessa-auth`. Which offers reach a person, who registered a key, who linked
  a gateway, whether a method is in the guest set and whether a session is
  live are read by the gateway and handed to Cedar; these rules hold for those
  facts as read.
- A team offer reaches a person through any team they are in, transitively:
  the registry hands Cedar the closure of their teams.
- Whether an offer may name a subject at all, and its lapse, are the
  registry's checks before Cedar is asked (`registry/offers.rs`).

## Requirements

- **GUEST-001**: A gateway's guest link is used only by the principal that made it, whatever else that caller may do.
  Required scenarios: linker-uses-link, other-caller-refused
- **GUEST-002**: A guest calls a method only while their session is live and the method is in the guest set.
  Required scenarios: live-guest-calls-guest-method, non-guest-method-refused, ended-guest-calls-nothing
- **GUEST-003**: An offer is kept only from the person a gateway's live registration names, and only that offer's sender withdraws it.
  Required scenarios: registered-owner-offers, someone-else-cannot-offer, sender-withdraws, someone-else-cannot-withdraw
- **GUEST-004**: An offer reaches the person it names and the people in the team it names, and nobody else.
  Required scenarios: person-reached, team-member-reached, nobody-else-reached
- **GUEST-005**: `organization.listKeys` publishes the organization's signing keys; `organization.attestGateway` accepts only a fresh possession proof for the caller (refusing wrong-person or ten-minute-old proofs with `gateway_proof_invalid`), signs the registration with an `organization.listKeys` key, and `organization.attestGuest` signs a five-minute guest session only while a live `shareOffers.create` reaches the caller (`no_offer` before or after withdrawal, `offer_not_found` for non-sender withdrawal) (`docs/state/services/auth/auth-org-attest.md`).
  Required scenarios: org-offers-attest-and-withdraw
- **GUEST-006**: Linking a personal gateway to an organization from Devices confirms the organization's name and key fingerprint, posts a single offer for a teammate when sharing a chat from the window (without duplicating on refocus), withdraws the offer when the share is revoked, re-offers on re-share, and clears remaining offers on Unlink (`docs/state/services/auth/auth-org-attest.md`, `docs/state/services/auth/auth-guest-bridge.md`).
  Required scenarios: org-link-window-and-offer-lifecycle
- **GUEST-007**: A linked teammate's window lists a colleague's shared chat, project, and issue under Shared with you named by the colleague's gateway, opens the chat over the bridge with image attachments and comments, shows away while the colleague's gateway is stopped and recovers when it returns, opens the project's chats read-only and tasks tab, accepts issue comments, and clears all rows and ends the open project once the colleague's gateway unlinks (`docs/state/services/desktop/workspace/teammate-reach.md`).
  Required scenarios: teammate-reach-bridge-window

## Expected outcomes

Each row is one question to the checked-in policy. "Today" is what it answers.
No row needed a decision: every one follows from a source above.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| G1 | An admin of the gateway (sharing.manage) that did not make the link uses it | refused | Guest bridge: "even one that may manage credentials" |
| G2 | A team offer when the person is in a child of the named team | reached (the closure is handed in) | Org attest `SignFor`: "an active member whom a live offer [...] reaches"; teams are transitive in O's registry |
| G3 | An offer whose subject is a person with the same id as a team the caller is in | not reached | the subject's kind is part of what it names |

## Plan

- [x] `policy-table` Table tests over each evaluator's `from_sources`, one per
  scenario, and a mutation test that every mutant of each policy file breaks a
  row (`nessa-policy-table`).
- [x] `eval` `org-offers-and-attestation.ts`, `org-link-and-offers-window.ts`, `guest-share-bridge-lifecycle.ts`, and `teammate-reach-window.ts` in `verification/eval/enterprise/stories/` replace `orgOffers`, `orgLink`, `guestShare`, and `teammateReach`.

## Verification

- `crates/nessa-auth/src/adapters/cedar/guest_bridge/tests.rs`
- `crates/nessa-auth/src/adapters/cedar/guest_call/tests.rs`
- `crates/nessa-auth/src/adapters/offer_policy/cedar/policy_tests.rs`
- `verification/eval/enterprise/stories/org-offers-and-attestation.ts`
- `verification/eval/enterprise/stories/org-link-and-offers-window.ts`
- `verification/eval/enterprise/stories/guest-share-bridge-lifecycle.ts`
- `verification/eval/enterprise/stories/teammate-reach-window.ts`
