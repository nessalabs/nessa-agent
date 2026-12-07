---
id: enterprise-visitor-session
title: "Admit a sibling organization's person as a visitor"
kind: statechart
status: proposed
parent: enterprise
summary: "Resource org B admits a person of sibling org A as a visitor on a
  short statement A signed toward B. B checks it against its own held view: A is
  a Joined sibling, the person is an Active member of A, A's sharing_in is On,
  the statement has not expired and names B, B's view is not too old, and the
  statement is not older than the newest one B accepted for that person. A signs
  only while its own view is fresh. The session principal is qualified by the
  signer, and it ends when B's view or B's own policy no longer supports it, or
  B's view passes its maximum age."
sources:
  - docs/state/tla/services/enterprise/VisitorSession.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/visitor-sessions.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/VisitorSession.tla
  config: tla/services/enterprise/VisitorSession.cfg
  steps:
    Init: "A is a Joined sibling, p an Active member of A, every rule On, and no
      statement or session yet."
    ALeaves: "The enterprise commits A leaving. Nothing reaches B until B applies a
      view."
    PGone: "The enterprise commits p no longer an Active member of A (removed from
      A, or Suspended or Removed as a person)."
    SetInOff: "A turns its sharing_in Off. A stops signing at once; B learns it from
      a later view."
    ApplyView: "B applies a newer view and in the same step ends every session that
      view no longer supports."
    ViewAges: "B's held view passes its maximum age. B ends every visitor session
      and admits none."
    SetOutOff: "B turns its sharing_out Off and ends the visitor session in the same
      step."
    ASeesB: "A applies a view that lists B as Joined."
    AViewAges: "A's held view passes its maximum age. A stops signing."
    ARefresh: "A fresh copy of the view reaches A."
    ADropsTeam: "A's registry moves to revision 2, which drops p from A's team. A
      statement signed at revision 1 may still be in someone's hands."
    Sign: "A signs a statement for its member p toward B, carrying A's registry
      revision."
    Admit: "B is handed a statement, maybe late or replayed, and admits a session
      only if every check passes."
    Tick: "Time passes. A statement ages and a session whose statement expires ends."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:15.622Z
  config: tla/services/enterprise/VisitorSession.cfg
  modelDigest: 564605751021125a2e55a1c7ab5c122689572924440e6dab81d4770ba0d30c05
  states: 1554
  held:
    - TypeOK
    - SignerIsJoinedSibling
    - VouchedPersonIsMemberOfSigner
    - NoSpeakingForOthers
    - NoSessionPastExpiry
    - StatementOnlyForItsTarget
    - SessionEndsWithItsCause
    - HomeOrgRuleHolds
    - StaleViewAdmitsNoVisitor
    - ResourceOrgRuleHolds
    - ResourceOrgSeesHomeRule
    - NewestStatementWins
    - VouchNeedsFreshView
    - Witness
  broke: []
  unchecked: []
---
# Admit a sibling organization's person as a visitor

Person p belongs to org A. Org B, a sibling in the same enterprise, shared
some work with p. When p opens it, B gives p a visitor session. B never
signs p in itself. A, p's home org, vouches for p with a short signed
statement, and B checks that statement against what B itself knows about
the enterprise. This page extends the guest models in
[guest session](../auth/auth-guest-session.md) and
[guest bridge](../auth/auth-guest-bridge.md): the same statement, the same
five-minute life, the same "check it where it is used".

How the visitor's window reaches B is [visitor connection](visitor-connection.md).
Which shares exist is [cross-org share](cross-org-share.md).

## Who owns what

| Fact | Owner | Read by |
| --- | --- | --- |
| Which orgs are Joined, which people are Active members of which org, each org's published sharing_in | The enterprise, one revision sequence | B through its held view, A through its own held view |
| B's held view and how old it is | B | B, at each admission and each view it applies |
| B's sharing_out | B | B, at admission; turning it Off ends sessions at once |
| A's sharing_in, whether A's view lists B as Joined, and whether A's view is past its maximum age | A | A, only when it signs |
| A's teams and their members, by A's registry revision | A | B, from the revision a statement carries |
| The visitor session and the statement it was admitted on | B's roster | B |
| The newest registry revision B accepted, per (signer, person) | B's roster | B, at each admission |

A statement names the person, the enterprise, the view revision A held, A's
registry revision, the org it is toward, and when it expires (five minutes at
most). The view revision is for the journal only: none of B's checks read it.
The registry revision is read by check 8 below. B never reads
a claim in it about which org the person belongs to. The session principal
is `org:<signer>/<person>`, built from the key that signed.

```mermaid
stateDiagram-v2
    [*] --> Checking: someone hands B a statement
    Checking --> Admitted: B accepts it
    Checking --> [*]: refused
    Admitted --> [*]: the statement expires
    Admitted --> [*]: B applies a view where A is not Joined
    Admitted --> [*]: B applies a view where p is not an Active member of A
    Admitted --> [*]: B applies a view where A's sharing_in is Off
    Admitted --> [*]: B turns sharing_out Off
    Admitted --> [*]: B's view passes its maximum age
```

## What B checks before it admits

All of these are read from B's own held view and B's own policy, never from
the statement:

1. The signer is listed as a Joined sibling. An org outside the enterprise,
   or one that has left, is refused.
2. The person is listed as an Active member of the signer. A sibling that
   vouches for someone who is not its member, or for one of B's own people,
   is refused.
3. The view shows the signer's sharing_in On. B reads this from its own view
   at admission and again on every view it applies.
4. The statement has not expired.
5. The statement is toward B. One signed toward C and replayed at B is refused.
6. B's view is not past its maximum age.
7. B's sharing_out is On.
8. The statement's registry revision is not older than the newest one B
   accepted for that signer and person. B keeps that newest revision. So when
   A's registry drops p from a team, a statement signed before that and
   replayed later cannot bring the team membership back.

A view keeps the member rows of an org after it leaves, so check 1 is not
implied by check 2. An org outside the enterprise has no member rows, so
either check alone refuses it.

## What A checks before it signs

A signs toward B only while A's own sharing_in is On, A's held view lists
B as Joined, and A's held view is not past its maximum age. So A's sharing_in is held twice: A refuses to sign, and B
refuses or ends the session once its own view shows it Off. B learns it
only from a view, so A's refusal is what takes effect first.

## Rules

- `SignerIsJoinedSibling`: every admitted session was signed by an org B's
  view listed as a Joined sibling.
- `VouchedPersonIsMemberOfSigner`: its person was listed as an Active member
  of that signer.
- `NoSpeakingForOthers`: its principal is qualified by its signer, so it is
  never one of B's own member principals and never one of another org's.
  This holds even for a person who is a member of both A and B: they visit as
  `org:A/p`, not as B's own p.
- `NoSessionPastExpiry`: no session outlives its statement.
- `StatementOnlyForItsTarget`: no session rests on a statement toward another org.
- `SessionEndsWithItsCause`: a session ends in the same step as any of its
  five causes: B applies a view in which (1) the signer is not Joined,
  (2) the person is not an Active member of the signer, or (3) the signer's
  sharing_in is Off; (4) B turns its sharing_out Off; (5) B's view passes its
  maximum age.
- `HomeOrgRuleHolds`: A never signs toward B while its sharing_in is Off or
  its view does not list B as Joined.
- `StaleViewAdmitsNoVisitor`: no session is live while B's view is past its
  maximum age. B admits none, and a session already admitted ends when the
  view ages out, not only new ones refused.
- `ResourceOrgRuleHolds`: B admits only while its own sharing_out is On.
- `ResourceOrgSeesHomeRule`: B admits only while its view shows the signer's
  sharing_in On, and ends the session once a view shows it Off.
- `NewestStatementWins`: no live session rests on a statement older than the
  newest one B accepted for that signer and person.
- `VouchNeedsFreshView`: A never signs while its own held view is past its
  maximum age.

## What is dropped as stale

- A view older than the one B holds is dropped, by enterprise revision.
- A statement past its expiry is refused, and the session on it ends.
- A statement older, by A's registry revision, than the newest B accepted for
  that signer and person is refused.
- A view past its maximum age is not dropped, but B ends every visitor
  session and stops all cross-org work on it until a fresh copy arrives.

Between the enterprise committing a change and B applying it, a session can
stay live. That lag is bounded twice: by the statement's five-minute life,
since A stops signing once its own view shows the change, and by the view's
maximum age.

## Bounded rule model

One resource org B, one home org A, a third sibling C that only appears as
the target of a statement A signed for p, which anyone can replay at B, and
an outsider E. Person p is a member of A and of B; q is a member of B only.
A may misbehave: it signs for q, and it signs for p claiming p is B's
person. E signs for anyone. A statement lives one tick. The enterprise makes
at most three changes (A leaves, p goes, A's sharing_in turns Off), each its
own revision. One session at a time. Deadlock checking is off.

A's registry has two revisions: the newer one drops p from a team. It moves
only while the enterprise has made no change, and the enterprise makes none
after it, to stay within the state budget. Check 8 reads nothing from B's
view, so the two do not interact. Once the registry has moved, a statement
signed at the older revision may be handed to B at any time; that is more
than a real replay can do, and the rule still holds.

The statement's view revision is not modelled. B's checks do not read it;
it is evidence for the journal only. The key that signs, and B's check that
it is one of the signer's statement keys in B's view, are folded into
"the signer": a statement signed with any other key names no signer B knows.

## Model coverage

Disposition: direct model. The bounded rule model section names the modelled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

`scripts/state-docs/probes/visitor-session.mjs` turns off one check at a time.

| Probe | Expected to break |
| --- | --- |
| Admit a statement whose signer B's view does not list as Joined | `SignerIsJoinedSibling` |
| Admit a sibling's statement for a person who is not its member | `VouchedPersonIsMemberOfSigner` |
| Qualify the principal by the org the statement claims | `NoSpeakingForOthers` |
| Admit an expired statement | `NoSessionPastExpiry` |
| Keep a session open after its statement expires | `NoSessionPastExpiry` |
| Admit a statement signed toward another org | `StatementOnlyForItsTarget` |
| Keep a session after a view says the signer left or the person is gone | `SessionEndsWithItsCause` |
| Keep a session after B turns its sharing_out Off | `SessionEndsWithItsCause` |
| The home org signs while its sharing_in is Off | `HomeOrgRuleHolds` |
| The home org signs toward an org its view does not list as Joined | `HomeOrgRuleHolds` |
| Admit a visitor on a view past its maximum age | `StaleViewAdmitsNoVisitor` |
| Keep a session when B's view passes its maximum age | `StaleViewAdmitsNoVisitor`, `SessionEndsWithItsCause` |
| Admit while B's sharing_out is Off | `ResourceOrgRuleHolds` |
| Admit while B's view shows the signer's sharing_in Off | `ResourceOrgSeesHomeRule` |
| Keep a session after a view shows the signer's sharing_in Off | `ResourceOrgSeesHomeRule`, `SessionEndsWithItsCause` |
| Admit a replayed statement older than the newest B accepted for that person | `NewestStatementWins` |
| The home org signs while its own view is past its maximum age | `VouchNeedsFreshView` |
| Witness: B admits a visitor | `Witness` |
| Witness: a person in both orgs visits B as the home org's person | `Witness` |
| Witness: a session is live after the signer left, before B's view shows it | `Witness` |
| Witness: a session is live after the person is gone, before B's view shows it | `Witness` |
| Witness: a session is live after the home org turns sharing_in Off | `Witness` |
| Witness: a live statement is refused because the signer left | `Witness` |
| Witness: an expired statement stays in hand | `Witness` |
| Witness: B's view passes its maximum age | `Witness` |
| Witness: B admits a visitor on a statement after the home org's registry dropped the team | `Witness` |
| Witness: B accepts a newer registry revision for the person | `Witness` |
| Witness: the home org's view passes its maximum age | `Witness` |
