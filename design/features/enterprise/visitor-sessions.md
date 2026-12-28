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
- **VISIT-005** [property]: B's admission rule answers by its stated order (other enterprise, not sibling, not member of signer, not toward here, expired, view too old, signer sharing-in off, sharing-out off, no offer, withdrawn since dial, dial ahead, subject not reaching, older statement, roster warming, admitted) with exactly one rule firing for every statement over a small domain of signers, people, targets and views.
- **VISIT-006**: A person of A visits B on a live offer; the window gets a statement from A, dials B, and calls visitor and shared-chat methods; the session ends when B withdraws the offer, A leaves, the person or team leaves the subject, the view ages out, or either rule turns off; older statements are refused and a restarted roster warms up before admitting.
  Required scenarios: visitor-opens-session, visitor-opens-shared-chat, offer-withdrawn-closes, new-share-keeps-session, home-leaves-closes, sharing-in-off-closes, sharing-out-off-closes, view-ages-closes, subject-gone-closes, statement-refreshed-before-expiry, two-windows, replayed-older-statement-refused, restart-warms-up
- **VISIT-007**: Every visitor admission, refusal, denial, vouch, and end is recorded in the session journal with the signer, the person, the statement's view revision and the cause; journal unavailability refuses admission while sweep still ends sessions. A denial on a call names the call and the visitor; one found by the gateway's own check names neither.
  Required scenarios: admission-journaled, refusal-journaled, denied-journaled, end-journaled, journal-down-on-admission, journal-down-on-sweep, vouch-journaled
- **VISIT-008**: Today's guest link between a personal gateway and one organization keeps working unchanged; unlinking a guest leaves enterprise visitors running; a visitor reaches only the methods the product manifest marks for someone let in by a statement (`guest`), and is refused every other with `not_allowed`, by the same policy as a guest.
  Required scenarios: guest-share-unchanged, unlink-leaves-visitors, visitor-reaches-only-visitor-methods
- **VISIT-009** [property]: Every visitor dial proof is bound to the exact challenge nonce, target organization, window key, share subject, and offer revision under the `nessa-visitor-dial/v1` domain.
- **VISIT-010** [model]: Every admitted visitor session ends with at most one journaled end record under concurrent sweep, refresh, hang-up, and shutdown.
  Model rules: enterprise-visitor-end-race#AtMostOneEnd, enterprise-visitor-end-race#NoCallAfterEnd
- **VISIT-011** [model]: Multiple windows of the same person hold independent visitor slots, and an older statement for the same signer and person never supersedes a newer one.
  Model rules: enterprise-visitor-windows#IndependentWindowSlots, enterprise-visitor-windows#NewestStatementAcrossWindows
- **VISIT-012** [model]: The visitor age timer wakes on view changes, offer changes, and statement/view deadlines so no visitor session outlives its statement or view maximum age.
  Model rules: enterprise-visitor-age-timer#NoCallPastAge, enterprise-visitor-age-timer#EndsInTime
- **VISIT-013**: Every `SessionKind` match site handles `SessionKind::Visitor` explicitly, and a visitor never takes a person or guest path.
  Required scenarios: kind-sites-exhaustive
- **VISIT-014** [model]: Per-connection visitor gate caches re-evaluate whenever the view revision, offer ledger generation, or roster generation advances, or the cached statement expires.
  Model rules: enterprise-visitor-gate-cache#NoStaleCacheAllow, enterprise-visitor-gate-cache#DeniedLoggedOncePerGeneration

- **VISIT-015**: A visitor's connection is the product connection. After the dial proof the visitor signs in by the ordinary handshake with the statement as its credential, and is served by the same loop as every session: it follows a shared chat, its turns, artifacts and issues as they change, and renews its statement with `guests.refresh`. The visitor roster is asked again for every call and every followed change, and its answer closes the connection when a fact the session rests on is gone. What a visitor leaves in a chat carries the name the enterprise knows them by.
  Required scenarios: visitor-follows-a-shared-chat, refresh-keeps-the-session, roster-end-closes-the-socket, dial-without-proof-opens-nothing, statement-refused-on-the-plain-connection, not-sent-the-owners-notices, named-as-the-enterprise-knows-them
- **VISIT-016**: `visitors.listOffers` answers the organizations that offer the caller something now, each once, with its name, the subject to dial as and that offer's revision, from the home organization's fresh view, which it asks the enterprise for again first, so that a share made a moment ago is told: an offer to the caller, or to a team the caller is in. A person's offer comes before a team's. Only an organization the caller would be vouched for toward is listed, by the same Cedar question `visitors.attest` asks, and only while that organization shares out. A view too old, or an offer the caller may not take because sharing in is off, is refused rather than answered empty.
  Required scenarios: offered-to-me, offered-to-my-team, not-anothers-offer, one-per-organization, new-offer-at-once, view-too-old, sharing-in-off, only-what-would-be-vouched
- **VISIT-017**: The window keeps one reach per organization that offers it something, from the offers read that names it until one that doesn't. Each attempt reads the offers again, asks for a statement for the window's own key and dials with the subject and revision it just read; a lost or refused connection is tried again with bounded backoff, and an organization that offers nothing any more ends its reach. An organization the window is signed in to that is away, or whose offers were not read whole, ends no reach and does not hold up the reaches made through the others. A reach belongs to the one sign-in it was made through and is renewed only there: once that sign-in is gone, or its connection is another one, the reach ends and the next read starts it over, holding nothing of the earlier one, with whoever is signed in then. While that sign-in offers the organization or is unread, the reach stays with it even if another names the organization too; a statement that could not be renewed is asked for again soon, not at the next half-life. The window key is made in the window, never leaves it and is not kept.
  Required scenarios: dials-with-the-newest-offer, refreshes-before-expiry, offer-gone-ends, offered-again-starts-again, refused-dial-waits, every-home-is-asked, unread-home-ends-nothing, ends-with-its-sign-in, another-sign-in-starts-empty, stays-with-its-home, visited-and-reached-are-one-list
- **VISIT-018**: An organization publishes the public address its gateway is served at, and the enterprise dials it there. A move to another address is published at the registry revision already kept; an older publication never brings an address back, and a late one at the same revision is published over once the enterprise's view shows it. A gateway served only on its own machine publishes none and is not visited.
  Required scenarios: moved-address-is-published, late-address-is-replaced, restart-keeps-the-address

## Plan

- [x] `model` VisitorSession, VisitorConnection, VisitorEndRace, VisitorWindows, VisitorAgeTimer, and VisitorGateCache with negative controls.
- [x] `trust` sibling trust from the view, the statement fields, Cedar visitor policy, B's admission rule (ENT-4 PR 1).
- [x] `connection` window key, direct dial `/visitor/session`, offer ledger, visitor roster, age timer (ENT-4 PR 1).
- [x] `shares` cross-org shares, Cedar conversation permits (`VisitorGroupClosures`), `visitor-opens-shared-chat`, immediate team publication on offer, and `verification/eval/` story (ENT-4 PR 2).

- [x] `one connection` the visitor socket is the product connection after its dial proof (VISIT-015); `visitor.refresh`, `visitor.status` and `visitor.hangUp` are gone: `guests.refresh`, the handshake's answer and closing the socket do their work.
- [x] `offers read` `visitors.listOffers` (VISIT-016).
- [x] `window` the reach in `@nessa/client` and Shared with you (VISIT-017).

## Adversarial review

See the contracts doc, section "Review". The first draft used the plain
enterprise person id as the visitor's principal, which would let any sibling
organization act as B's own owners in Cedar; the principal now stays
org-qualified. The models added that B checks A's sharing in itself rather
than trusting A alone, and that live sessions end when the view ages out.

## Verification

Models: `docs/state/services/enterprise/visitor-session.md` and
`visitor-connection.md`, controls in `scripts/state-docs/probes/`.
