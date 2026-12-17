---
id: enterprise-org-publication
title: "Publish an organization's people and rule to the enterprise"
kind: statechart
status: proposed
parent: enterprise
summary: "Each org tells the enterprise its members, team names, directory
  policy and needs, numbered by its own publication revision. Publications can
  arrive late, out of order or twice. The enterprise keeps the newest from each
  Joined org and computes every other org's view from what it keeps. A Hidden
  org's people, membership rows and team names are not sent, except for the
  people an org already needs. A need is accepted only while the org holds a
  live offer for it, and lapses when the offer is withdrawn."
sources:
  - docs/state/tla/services/enterprise/OrgPublication.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-directory.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/OrgPublication.tla
  config: tla/services/enterprise/OrgPublication.cfg
  steps:
    Init: "Three Joined orgs. o1 holds p1 and o2 holds p2, who is in o2's team t2;
      o1 and o2 are Listed. o3 is Hidden and holds p1 and p3. The enterprise
      keeps each org's first publication. No needs, no offers."
    Publish: "An org writes its next publication: o1 adds needs for p2, p3 and team
      t2; o2 turns Hidden."
    MakeOffer: "o1 shares with a person or team its view carries now, and makes an
      offer for it. The enterprise carries the offer."
    Withdraw: "o1 ends that share and withdraws the offer. The need for it lapses in
      the same step."
    Deliver: "A publication reaches the enterprise, maybe late or twice, and is kept
      only if its org is Joined and it is newer."
    Leave: "o2 stops being Joined. Its kept publication stays but is not used."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:10.942Z
  config: tla/services/enterprise/OrgPublication.cfg
  modelDigest: a9d8a6ca03dc2c648bf9ed6dd371fe2f3078c0c82070a47012103ab4e452e63a
  states: 532
  held:
    - TypeOK
    - PublicationNeverGoesBack
    - OnlyJoinedOrgsPublish
    - HiddenPeopleNotSent
    - HiddenMembershipOnlyForNeeds
    - HiddenTeamsNotSent
    - NeededPeopleStillSent
    - NeededMembershipStillSent
    - HiddenNeedsTheirOffer
    - NeedsOnlyWithLiveOffer
    - OfferedNeedsKept
    - Witness
  broke: []
  unchecked: []
---
# Publish an organization's people and rule to the enterprise

Each org owns its own people, teams and directory policy. The enterprise
needs some of that to tell other orgs who is who. So each org sends the
enterprise an **org publication**:

- its members (and their roles),
- its team names,
- its policy: directory Listed or Hidden, sharing out and in,
- its `needs`: the people and the teams it already shares with. For a
  team, the enterprise sends the team's members as people. So a share with
  a team keeps working after the team's org turns Hidden.

The org numbers each publication with its own publication revision. The
enterprise keeps one publication per org: the newest it has seen.

From what it keeps, the enterprise works out `view_for(X)`, the facts it
signs and sends to org X. The view is not stored by itself. It is a function
of the kept publications and of which orgs are Joined, so it can never
disagree with them.

When X shares with a person or a team, X makes an **offer**: a pointer
that says "X shared something with them". X makes and withdraws its offers;
the enterprise carries them.

## Who owns what

- **Each org** owns what it publishes and its publication revision. Nobody
  else writes either.
- **Each org** owns its offers: it makes them and withdraws them. The
  enterprise only carries them.
- **The enterprise** owns which orgs are Joined, the publication it keeps
  per org, and which of an org's `needs` it accepted. It computes each view.
- **Each receiving org** holds the view it was sent, ordered by the
  enterprise's revision (see [the view](view.md)).

## The kept publication

```mermaid
stateDiagram-v2
    [*] --> Kept: first publication
    state Kept {
        [*] --> Listed
        Listed --> Hidden: newer publication says Hidden
        Hidden --> Listed: newer publication says Listed
    }
    Kept --> Kept: older or same revision arrives / dropped
    Kept --> NotJoined: the org leaves
    NotJoined --> NotJoined: a publication arrives / refused
    NotJoined --> [*]
```

A publication that is not newer than the kept one is dropped. That covers a
late one, one that arrives out of order, and a replay. An org that is not
Joined cannot publish: its publication is refused, and its kept one is no
longer used for anyone's view.

## Accepting needs

When the enterprise keeps a publication from X, it accepts a need for p (or
for a team) only while it holds a live offer from X to p. A need without one
is dropped. X can make an offer only to someone its view carries, so
`needs` keeps a person X already shared with; it cannot find a person in a
Hidden org.

The check is the offer, not the view now. Here is why. X shares with p
while p's org H is Listed, and makes the offer. H turns Hidden, and that
publication reaches the enterprise before X's need for p. p is no longer
found in X's view, but the offer is live, so the need is kept.

When X withdraws the offer, the need lapses with it. The enterprise drops it
in the same step, so the next view it sends X no longer carries p for that
need. A later publication from X that still names p is trimmed.

## What X's view carries

X gets a person if the person is:

- a member of X, or
- a member of a Joined org other than X that is Listed, or
- in X's accepted `needs`, or a member of a team in them, while they are
  still a member of some Joined org.

X gets a membership row (person, org) for X itself and for Joined Listed
orgs. For a person X's accepted `needs` cover, X also gets their rows for
Joined Hidden orgs. A visitor check asks "is this person an Active member of
the signer", so without that row, hiding would end the person's access.
Hiding stops discovery only.

X gets team names only for X and for Joined Listed orgs. A needed team of a
Hidden org reaches X as its members only, never by name.

## Rules

- `PublicationNeverGoesBack`: the enterprise never replaces a kept
  publication with an older one.
- `OnlyJoinedOrgsPublish`: a publication from an org that is not Joined is
  refused.
- `HiddenPeopleNotSent`: a person whose only memberships are in Hidden orgs
  other than X, and who is not in X's needs, is not in X's view.
- `HiddenMembershipOnlyForNeeds`: X's view carries a row (p, H) for a
  Hidden org H other than X only when p is in X's accepted needs.
- `HiddenTeamsNotSent`: X's view never carries a team name of a Hidden org
  other than X.
- `NeededPeopleStillSent`: a person X's accepted `needs` cover, by name or
  as a member of a needed team, is in X's view while they are a member of
  any Joined org.
- `NeededMembershipStillSent` (added by this model): X's view carries every
  Joined membership of a person in X's accepted needs, Hidden or not.
- `NeedsOnlyWithLiveOffer`: every need the enterprise holds for X has a
  live offer from X.
- `OfferedNeedsKept`: a need with a live offer is never dropped, even if X
  cannot find that person in its view now.
- `HiddenNeedsTheirOffer`: X receives a Hidden org's row for p only while X
  has a live offer to p, or to a team of that org p is in.

## What the model shows

- **Newest-wins is enough for ordering.** Every replayed or reordered
  publication is dropped, and the view is a pure function of what is kept,
  so no view can carry a fact from an older publication.
- **Checking needs against the view now loses shares.** With that check,
  a need that arrives after the person's org hid is dropped, and X loses a
  share it made in good faith. Checking the offer fixes it.
- **A needed person needs their Hidden rows.** Sending the person without
  the row (p, H) would make the visitor check refuse them.

## Bounded rule model

Three orgs, three people and one team. o1 holds p1, makes and withdraws
offers, and may publish needs for p2, p3 and team t2. o2 holds p2, who is
in t2; it starts Listed, may turn Hidden once, and may leave. o3 is Hidden
from the start and holds p1 and p3. So a Hidden org holds a person a Listed
org also holds, and p3 is never sent to o1, so o1 can never offer to p3.
At most two publications per org (one for o3). Team names are modelled by
their owning org.

Offers here take effect at once; how they arrive late, out of order or
again is [offer delivery](offer-delivery.md). The model does not cover the
sharing policy fields, roles, the view's
signature, revision and maximum age ([the view](view.md)), or how a
receiving org applies its view.

## Negative controls and witnesses

`scripts/state-docs/probes/org-publication.mjs` turns off one guard at a
time.

| Probe | Expected to break |
| --- | --- |
| Keep a replayed older publication over a newer one | `PublicationNeverGoesBack` |
| Keep a publication from an org that has left | `OnlyJoinedOrgsPublish` |
| Send a Hidden org's people to every org | `HiddenPeopleNotSent` |
| Send a Hidden org's membership rows with any person who is sent | `HiddenMembershipOnlyForNeeds` |
| Hold back a needed person's Hidden membership rows | `NeededMembershipStillSent` |
| Send a Hidden org's team names | `HiddenTeamsNotSent` |
| Ignore needs when the view is made | `NeededPeopleStillSent` |
| Send only the people a team share names, not the team's members | `NeededPeopleStillSent` |
| Keep a need after its offer is withdrawn | `NeedsOnlyWithLiveOffer` |
| Accept a need without a live offer | `HiddenNeedsTheirOffer`, `NeedsOnlyWithLiveOffer` |
| Accept a need only for a person found in the view now | `OfferedNeedsKept` |
| Witness: a replayed older publication is dropped | `Witness` |
| Witness: a publication from an org that left is refused | `Witness` |
| Witness: a need is trimmed | `Witness` |
| Witness: a need lapses when its offer is withdrawn | `Witness` |
| Witness: a needed team's member is sent with their Hidden org's row | `Witness` |
| Witness: a person of a Hidden org is not sent | `Witness` |
| Witness: a needed person is sent while their only org is Hidden | `Witness` |
| Witness: a needed person stops being sent once no Joined org holds them | `Witness` |
| Witness: a person is sent without their Hidden org's membership row | `Witness` |
| Witness: a needed person is sent with their Hidden org's membership row | `Witness` |
| Witness: a need arrives after the person's org hid and is kept by its offer | `Witness` |
