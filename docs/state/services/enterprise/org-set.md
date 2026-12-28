---
id: enterprise-org-set
title: "Say which organizations an enterprise holds"
kind: statechart
status: proposed
parent: enterprise
summary: "Each enterprise keeps one row per organization: Invited, Joined,
  Leaving or Left. Every organization is in exactly one enterprise, alone in an
  enterprise of one if nowhere else. An organization joins only on its own
  admin's acceptance of that one invite, signed from the enterprise it is in
  now, and every change commits only against the revision its writer read."
sources:
  - docs/state/tla/services/enterprise/EnterpriseOrgSet.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/EnterpriseOrgSet.tla
  config: tla/services/enterprise/EnterpriseOrgSet.cfg
  steps:
    Read: "An admin reads an enterprise and keeps its revision."
    Conflict: "The admin's write names a revision that is no longer the stored one;
      the store refuses it and the admin reads again."
    Invite: "An enterprise admin invites an organization."
    Accept: "The organization's admin, while the organization is alone, signs an
      acceptance of that invite with the organization's key. It names the invite
      and the enterprise of one the organization is in."
    Join: "The store joins the organization if no other enterprise holds it and the
      acceptance names its current enterprise."
    Leave: "The organization's admin asks to leave."
    Remove: "An enterprise admin removes a joined organization."
    Finish: "The organization's shares have ended. The store records that it left,
      and in the same step the organization is alone in a new enterprise of
      one."
    Restore: "Only in a negative control: a restored backup puts an older revision
      number back."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:11.950Z
  config: tla/services/enterprise/EnterpriseOrgSet.cfg
  modelDigest: 5816ee7a6790c03524b357adeafe6145ccfc83d9339c75a1aac8a869afb06b13
  states: 809
  held:
    - TypeOK
    - OneEnterprisePerOrg
    - JoinNeedsBothSides
    - RevisionNeverLowered
    - NoLostUpdate
    - InviteUsedOnce
    - EveryOrgInOneEnterprise
    - AcceptanceNotReused
    - Witness
  broke: []
  unchecked: []
---
# Say which organizations an enterprise holds

An enterprise holds one or more organizations. The enterprise's store is the
only place that says which. It keeps one row per organization, and one
revision for the whole enterprise. Each organization's own copy of this fact
is its [view](view.md), and that is a cache.

Every organization is in exactly one enterprise. An organization that is in
no larger enterprise is alone in an enterprise of one. It is invited like any
other organization.

```mermaid
stateDiagram-v2
 [*] --> Alone
 Alone --> Invited: an enterprise admin invites
 Invited --> Joined: its admin's acceptance is shown, and it names the enterprise the org is in now
 Joined --> Leaving: the org admin leaves
 Joined --> Leaving: an enterprise admin removes it
 Leaving --> Left: its shares have ended
 Left --> Alone: at once, in a new enterprise of one
```

Leaving is never one step. An organization that leaves, or is removed, goes
to Leaving first. It stays Leaving while its cross-org shares end. When the
leave finishes, its row is Left and the organization is at once an
enterprise of one.

Two sides must agree before an organization joins. An enterprise admin
issues the invite. The organization's admin signs an acceptance of that same
invite with the organization's key. Either one alone does nothing.

An acceptance names one invite and the enterprise the organization is in as
its admin signs it. An organization in a larger enterprise leaves first, so
it signs only while alone. The acceptance is void the moment it is refused or
used, or its invite expires or is withdrawn. It never carries over a move. If
an organization accepts E1 and E2, joins E1 and later leaves, it is alone in
a new enterprise of one, and its old acceptance of E2 no longer names where
it is. E2 can take it only after its admin signs again.

The authority may never have seen the organization: its enterprise of one is
then its own gateway's, and the invite is what lets it in (see
[the caller proof](caller-proof.md)). The authority cannot compare the
enterprise the acceptance names with one it does not hold; the invite, used
once, still keeps an old acceptance from joining twice.

A new enterprise names no admin. Its first join makes the person who accepted
it the admin.

Every change names the revision its writer read. The store decides in one
step:

1. The revision is not the stored one: refused as a conflict. The writer
   reads again.
2. The step is not allowed from the row's state (for example, joining a row
   that is not Invited): refused.
3. A join while another enterprise holds the organization (Joined or
   Leaving there), or with an acceptance that names an earlier enterprise of
   one: refused. That acceptance is void.
4. Otherwise the row changes and the enterprise's revision goes up by one.

## Rules

- `OneEnterprisePerOrg`: an organization is Joined or Leaving in at most one
  enterprise.
- `EveryOrgInOneEnterprise`: every organization is Joined in exactly one
  enterprise, its enterprise of one included. The one exception is the
  Leaving step: then it is Leaving in exactly one enterprise and Joined in
  none. When the row reaches Left, it is Joined in its new enterprise of one
  in the same step.
- `JoinNeedsBothSides`: an organization is Joined, Leaving or Left only after
  an enterprise admin invited it and its own admin accepted that same invite.
- `AcceptanceNotReused`: a join uses only an acceptance signed from the
  enterprise the organization is in now. An acceptance from before a move
  never joins.
- `RevisionNeverLowered`: an enterprise's revision is the highest it ever
  committed. A restored backup does not put an older number back.
- `NoLostUpdate`: a change commits only against the revision its writer read.
- `InviteUsedOnce`: an invite joins its organization at most once. Showing the
  same acceptance again, after the organization left, does not bring it back.

## Who owns what

- The enterprise's store owns each row and the revision. Only it decides.
- Each organization's admin owns the acceptance. The store checks that the
  organization's key signed it, that it names this enterprise's open invite,
  and that it names the enterprise the organization is in now.
- An admin's read revision is the admin's own. It is stale as soon as anyone
  else commits, and the store drops a write made against it.
- What is dropped as stale: a write against an older revision, by the
  enterprise's revision; an acceptance that names an earlier enterprise of
  one, by which enterprise the organization is in.

## What the model shows

- **The revision check is what stops a lost update.** Two admins that both
  read revision 1 cannot both commit.
- **The single-holder check belongs to the join.** Two enterprises can invite
  the same organization, and the organization can accept both. Only the first
  join commits. The other is refused.
- **An acceptance must name where the organization is.** Without that, an
  acceptance kept from before a move joins a second enterprise later, with
  nothing new from the organization's admin.
- **Leaving must land somewhere.** If Left did not start a new enterprise of
  one, the organization would be in no enterprise at all.
- **An invite is spent by the join.** Without that, the same acceptance joins
  the organization again while it is Leaving.

## Bounded rule model

Two enterprises, two organizations (symmetric). Each organization starts
alone. One admin that reads, holds what it read and writes later, and one
quick admin that reads and writes in one step, so the slow one can be
overtaken. The slow admin reads only while an enterprise is at revision 0 to
2, and may fall at most one revision behind before it writes or is refused.
The store's own steps (join, finish) are quick. An invite is issued at most
once per enterprise and organization, and an admin signs at most one
acceptance of it. Withdrawal and expiry of an invite, and the enterprise of
one's own store and revision, are not modelled. The model does not cover the
enterprise's other facts (person records, keys, admins, policy) or how shares
end while an organization is Leaving (the cross-org share model covers that).

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| An organization joins while another enterprise still holds it | `OneEnterprisePerOrg`, `EveryOrgInOneEnterprise` |
| An organization joins an enterprise that never invited it | `JoinNeedsBothSides` |
| An enterprise admin joins an organization that never accepted | `JoinNeedsBothSides` |
| An acceptance signed for another organization is taken | `JoinNeedsBothSides` |
| A restored backup puts back an older revision number | `RevisionNeverLowered` |
| A change commits over a revision its writer never read | `NoLostUpdate` |
| An acceptance that was already used joins the organization again | `InviteUsedOnce` |
| An acceptance signed before the organization joined and left another enterprise still joins | `AcceptanceNotReused` |
| An organization that left is in no enterprise | `EveryOrgInOneEnterprise` |
| Witness: an organization joins | `Witness` |
| Witness: an organization leaves | `Witness` |
| Witness: an organization that left one enterprise joins another | `Witness` |
| Witness: one enterprise holds two organizations | `Witness` |
| Witness: a writer holds a revision another admin has moved past | `Witness` |
| Witness: an accepted invite is refused while another enterprise holds the org | `Witness` |
| Witness: an acceptance signed before the organization moved is shown and refused | `Witness` |
| Witness: an organization that left is alone in a new enterprise of one | `Witness` |
| Witness: two enterprises invite the same organization | `Witness` |
