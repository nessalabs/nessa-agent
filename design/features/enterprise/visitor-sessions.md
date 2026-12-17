# Visitor sessions between sibling organizations

## User intent

Saurav (2026-12-06): "lets have the ability to share with other org" and
"orgs in the same company can share". Each organization runs as its own
gateway, so a person of organization A who opens work organization B shared
with them must reach B's gateway as a visitor B can trust, without B owning
that person and without A being able to speak for anyone else.

This extends Track G guest sessions (`docs/state/services/auth/auth-guest-session.md`):
the home organization still signs a short statement, and the principal stays
qualified by the signer (`org:<A>/<id>`). What changes is the source of trust
(the enterprise view instead of one org link) and the connection (the
window dials B directly instead of through a personal gateway's bridge).
Today's link between a personal gateway and one organization is unchanged.

## Requirements

- **VISIT-001** [model]: B admits a visitor only on a statement signed by a Joined sibling for a person B's view lists as an Active member of that signer, made toward B, not expired, newest B accepted for that signer and person, while B's view is fresh.
  Model rules: enterprise-visitor-session#NewestStatementWins, enterprise-visitor-session#SignerIsJoinedSibling, enterprise-visitor-session#VouchedPersonIsMemberOfSigner, enterprise-visitor-session#StatementOnlyForItsTarget, enterprise-visitor-session#NoSessionPastExpiry, enterprise-visitor-session#StaleViewAdmitsNoVisitor
- **VISIT-002** [model]: A visitor's principal is always qualified by its signer, so no organization can speak for B's own people or for another organization's people.
  Model rules: enterprise-visitor-session#NoSpeakingForOthers
- **VISIT-003** [model]: Both organizations' rules hold: A signs nothing toward B while A's sharing in is Off or A's view does not hold B as Joined; B admits nothing while its sharing out is Off or its view shows A's sharing in Off; a session ends in the step B applies a view that removes any fact it rests on, or the view passes its maximum age.
  Model rules: enterprise-visitor-session#VouchNeedsFreshView, enterprise-visitor-session#HomeOrgRuleHolds, enterprise-visitor-session#ResourceOrgRuleHolds, enterprise-visitor-session#ResourceOrgSeesHomeRule, enterprise-visitor-session#SessionEndsWithItsCause
- **VISIT-004** [model]: A visitor connection is open only on a live offer from B, for the key the statement names, held by a window of that person, resting on an unexpired statement; a dial for an older offer revision opens nothing; a closed connection needs a new dial.
  Model rules: enterprise-visitor-connection#SessionNeedsLiveOffer, enterprise-visitor-connection#KeyBoundToPerson, enterprise-visitor-connection#StaleDialDropped, enterprise-visitor-connection#NoConnectionPastStatement, enterprise-visitor-connection#ClosedStaysClosed
- **VISIT-005** [property]: B's admission rule answers by its stated order (not sibling, not member, wrong target, expired, view too old, rule off, admitted) for every statement over a small domain of signers, people, targets and views.
- **VISIT-006**: A person of A opens a chat B shared with them from Shared with you; the window gets a statement from A, dials B, and reads it; the session ends when B withdraws the offer, A leaves, the person is removed, or either rule turns off.
  Required scenarios: visitor-opens-shared-chat, offer-withdrawn-closes, home-leaves-closes, sharing-off-closes, statement-refreshed-before-expiry, two-windows
- **VISIT-007**: Every visitor admission, refusal and end is recorded in B's session journal with the signer, the person, the statement's view revision and the cause.
  Required scenarios: admission-journaled, refusal-journaled, end-journaled
- **VISIT-008**: Today's guest link between a personal gateway and one organization keeps working unchanged.
  Required scenarios: guest-share-unchanged

## Plan

- [x] `model` VisitorSession and VisitorConnection with negative controls (E0a).
- [ ] `trust` sibling trust from the view, the statement fields, B's admission rule (E4 PR 1).
- [ ] `connection` window key, direct dial, offers (E4 PR 1).
- [ ] `stress` steps `crossOrgShare`, `orgSharingOff`, `orgLeaves`; `VISIT-008` is covered by `verification/eval/enterprise/stories/guest-share-bridge-lifecycle.ts` (E4).

## Adversarial review

See the contracts doc, section "Review". The first draft used the plain
enterprise person id as the visitor's principal, which would let any sibling
organization act as B's own owners in Cedar; the principal now stays
org-qualified. The models added that B checks A's sharing in itself rather
than trusting A alone, and that live sessions end when the view ages out.

## Verification

Models: `docs/state/services/enterprise/visitor-session.md` and
`visitor-connection.md`, controls in `scripts/state-docs/probes/`.
