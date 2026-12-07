---
id: enterprise-cross-org-share
title: "Share work with a sibling organization's people and teams"
kind: statechart
status: proposed
parent: enterprise
summary: "Org B shares its work with a person of the enterprise or a team of a
  sibling org. A grant commits only while B's held view is fresh and, in it,
  both orgs are Joined, B's sharing_out is On and the subject's org has
  sharing_in On. Every access asks the same test again. An org leaving ends the
  shares that lost their path; a rule turned Off refuses access while it is Off;
  hiding ends nothing."
sources:
  - docs/state/tla/services/enterprise/CrossOrgShare.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/cross-org-shares.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/CrossOrgShare.tla
  config: tla/services/enterprise/CrossOrgShare.cfg
  steps:
    Init: "A and C are Joined siblings of B with sharing_in On, A is Listed, B's
      sharing_out is On. p1 is in A; p2 is in A and C, not in B. No share."
    BeginGrant: "Someone asks B to share with p1, p2 or team tA of A. B admits it
      against the view it holds."
    CommitGrant: "B writes the row with a role, deciding again against the view it
      holds now. A grant the newer view refuses is dropped, and so is a
      cross-org grant while that view is past its maximum age."
    Revoke: "Someone takes the share back."
    Expire: "The clock passes the share's end time. Nothing is written."
    LeaveA: "B applies a view where A is not Joined. In the same write B ends every
      share whose subject has no path left."
    SetInA: "B applies a view where A turned sharing_in Off or On. The row stays."
    SetInC: "B applies a view where C turned sharing_in Off or On. The row stays."
    HideA: "B applies a view where A is Hidden. Nothing ends."
    P2LeavesA: "B applies a view where p2 is no longer a member of A."
    RemoveP2: "B applies a view where the enterprise Removed p2."
    SetOutB: "B turns its own sharing_out Off or On. It takes effect at once."
    P2JoinsB: "p2 becomes a member of B."
    FreshFlips: "B's view passes its maximum age, or a fresh copy of it arrives."
    Visit: "A visitor vouched by A or C reads, comments or uses. B asks every rule
      again."
    MemberAccess: "A member of B reaches a share made to them. No sharing rule is asked."
    Drive: "A visitor with a use share drives a turn. B pays and records it under
      the visitor's org-qualified principal."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:09.830Z
  config: tla/services/enterprise/CrossOrgShare.cfg
  modelDigest: 0095b408fd3b949b0f947b2098eefbe5dcf2e5b8e96aa31e61a70c6029adbac6
  states: 1480
  held:
    - TypeOK
    - GrantNeedsBothRules
    - GrantNeedsFreshView
    - AccessNeedsBothRulesNow
    - NoShareAfterLeave
    - PersonShareFollowsThePerson
    - TeamShareStaysWithItsOrg
    - RoleRespected
    - ResourceOrgPays
    - HidingKeepsShares
    - NoResharing
    - Witness
  broke: []
  unchecked: []
---
# Share work with a sibling organization's people and teams

Org B owns its work and the shares on it. In an enterprise, B can share a
resource with people and teams of its sibling orgs, not only its own. This
page follows one share row on one resource of B.

A share names a subject and a role. The subject is one of two things:

- **A person**, by the enterprise person id. The same person may be a member
  of B, of sibling A, of sibling C, or of several at once. The share follows
  the person, not the org they came through.
- **A team of a sibling org**, named with its org (team `tA` of A). Only A can
  say who is in it.

Roles are read, comment and use, as in
[sharing within one organization](../auth/auth-resource-shares.md).

## Who owns what

- **The enterprise**, through the view B holds: which siblings are Joined,
  each sibling's sharing_in and directory policy, who each sibling lists as a
  member, and whether a person is Removed. B reads its held view at each
  grant and each access. It never keeps its own copy.
- **B itself**: its sharing_out, its own members, and the share rows. B's own
  facts take effect at once. They do not wait for a view.
- **The visitor's home org**: the statement that names the person and the
  teams of that org they are in. B believes it only for a person its view
  lists under the signer, and only for the signer's own teams.

B holds one view at a time, ordered by revision. A view with an older
revision than the one B holds is dropped. While B's view is past its maximum
age, B writes no cross-org grant. A grant to one of B's own members does not
need the view. Access on an aged view is refused by
[the visitor session](visitor-session.md), which ends; this model checks the
grant side only.

## The two sharing rules

Crossing from B to a sibling X needs both sides to agree, at that moment, in
B's held view:

- both orgs are Joined,
- B's sharing_out is On,
- X's sharing_in is On.

B asks this when it writes a grant and again at every access. X also enforces
its own side by refusing to sign statements toward B. Nothing is written when
a rule changes.

```mermaid
stateDiagram-v2
    [*] --> NotShared
    NotShared --> Admitted: owner asks, both rules hold
    Admitted --> Shared: written, both rules still hold
    Admitted --> NotShared: a newer view refuses it at the write
    Shared --> Shared: a rule turned Off or on, the org Hidden
    Shared --> Ended: the end time passes
    Shared --> NotShared: revoked
    Shared --> NotShared: the subject's org leaves and no path is left
    Ended --> NotShared: revoked
```

While a share is Shared, each access decides on its own. A rule turned Off
refuses access while it is Off. The row stays, so turning the rule back On
lets access in again.

## Rules

- `GrantNeedsBothRules`: a cross-org grant commits only while both rules
  hold in B's held view. B decides again in the write, so a grant admitted
  against an older view and overtaken by a newer one is dropped.
- `GrantNeedsFreshView`: a cross-org grant commits only while B's held view
  is within its maximum age. A grant admitted on a fresh view is dropped if
  the view ages before the write.
- `AccessNeedsBothRulesNow`: every visitor access that B allows satisfies
  both rules at that moment.
- `NoShareAfterLeave`: when B applies a view where A is not Joined, the same
  write ends every share to a team of A, and every share to a person who is
  neither a member of B nor a member of another Joined sibling with
  sharing_in On. This extends
  [`OrgSharesGoneWhenUnlinked`](../auth/auth-guest-settle.md): there, a
  personal gateway leaving its org ends the org's shares.
- `PersonShareFollowsThePerson`: a share to a person reaches that person as
  a member of B, and as a visitor vouched by any Joined sibling that lists
  them and passes both rules. It reaches nobody else, and not a Removed
  person.
- `TeamShareStaysWithItsOrg`: a share to team tA reaches only visitors whose
  statement A signed and says they are in tA.
- `RoleRespected`: no access goes past the share's role.
- `ResourceOrgPays`: a turn a visitor drives is charged to B and recorded as
  `org:<A>/<person>`, never as one of B's own people.
- `HidingKeepsShares`: a sibling turning Hidden ends no share and refuses no
  access that was allowed before.
- `NoResharing`: a visitor never grants or revokes.

## What the model shows

- **A Hidden org must still send the rows B needs.** The view rule as first
  written sends membership rows only for Listed orgs. Then, once A turns
  Hidden, B can no longer see that p1 is a member of A and refuses p1's
  visit. That breaks `HidingKeepsShares`. The model sends a Hidden org's
  membership rows for the people in B's `needs`.
- **`needs` must cover team members, not only people.** A team share to tA
  names no person, so a `needs` of people only sends no row for tA's members
  once A is Hidden, and B refuses them. The model has B's `needs` cover the
  members of the teams it shares with. The enterprise can send those
  people's rows without sending the Hidden org's team names.
- **The leave rule reads a rule that may be Off for a moment.** p2 is in A
  and C. If C's sharing_in happens to be Off when A leaves, p2 has no path at
  that instant, so p2's share ends, and it stays ended when C turns sharing_in
  back On. Had C been On, the share would have lived. The approved rule says
  this; the feature should say plainly that it is intended.

## Bounded rule model

Three orgs: B owns the resource, A and C are siblings. C stays Joined. Two
people: p1 is only in A; p2 is in A and C and may join B. One team, tA of A.
One share row is followed at a time. At most two view advances and own-fact
changes happen in a run. B's view may age and be refreshed
any number of times; that is not counted as a change. A statement is any combination of signer, person
and team claim, the false ones too; B's checks decide which it believes.

The model does not cover statement signing and expiry, the visitor's key and
the offer ([the visitor session](visitor-session.md)), the view's maximum age
at access (one flag, `bFresh`, covers it at grant), how B's `needs` reaches the enterprise (B's org publication), an org's Leaving and Left states
apart from "not Joined", or the turn stopping when access ends (as
[sharing within one organization](../auth/auth-resource-shares.md) does it).

## Negative controls and witnesses

`scripts/state-docs/probes/cross-org-share.mjs` turns off one guard at a time.

| Probe | Expected to break |
| --- | --- |
| Share with a person whose only org has left | `GrantNeedsBothRules` |
| Share out while the resource org's sharing_out is Off | `GrantNeedsBothRules` |
| Share with an org whose sharing_in is Off | `GrantNeedsBothRules` |
| Write a grant an older view admitted | `GrantNeedsBothRules` |
| Write a cross-org grant while B's view is past its maximum age | `GrantNeedsFreshView` |
| Admit a visitor from an org that has left | `AccessNeedsBothRulesNow` |
| Let sharing_out Off stop new shares only, not access | `AccessNeedsBothRulesNow` |
| Let sharing_in Off stop new shares only, not access | `AccessNeedsBothRulesNow` |
| Keep a team's share after its org leaves | `NoShareAfterLeave` |
| Keep a person's share after their last path leaves | `NoShareAfterLeave` |
| Let an org vouch for someone it does not list | `PersonShareFollowsThePerson` |
| Admit a visitor the enterprise has Removed | `PersonShareFollowsThePerson` |
| Lose a person's share when they sign in as B's member | `PersonShareFollowsThePerson` |
| Let another org's statement claim a team of A | `TeamShareStaysWithItsOrg` |
| Let a read share comment and drive a turn | `RoleRespected` |
| Charge the visitor's home org for the turn | `ResourceOrgPays` |
| Record a visitor's turn under B's own person | `ResourceOrgPays` |
| Drop a Hidden org's member rows from B's view | `HidingKeepsShares` |
| Send rows for shared people only, not team members | `HidingKeepsShares` |
| End shares to an org when it turns Hidden | `HidingKeepsShares` |
| Let a visitor grant or revoke | `NoResharing` |

Witnesses show that these states occur: a person's share outlives one of
their orgs leaving; a visitor from C drives after A left; a row stays while
sharing_in is Off; a member of B reads while sharing_out is Off; a view
advance overtakes an admitted grant; a visitor and a team member from a
Hidden org still read; a Removed person is refused; a team member drives; a
share passes its end time; a Removed person's row stays; a rule turned Off
leaves a share with no path; a grant is pending when B's view ages.
