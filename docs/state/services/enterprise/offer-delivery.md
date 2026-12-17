---
id: enterprise-offer-delivery
title: "Carry an organization's offers to the enterprise in any order"
kind: statechart
status: proposed
parent: enterprise
summary: "An organization sends each offer and each withdrawal with its own
  share revision, and any of them can arrive late, out of order or again. The
  enterprise keeps the live offer and a withdrawal mark, so a replayed old offer
  never comes back after its withdrawal or after the organization left."
sources:
  - docs/state/tla/services/enterprise/OfferDelivery.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-enterprise/src/domain/change.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/OfferDelivery.tla
  config: tla/services/enterprise/OfferDelivery.cfg
  steps:
    Init: "X is Joined and shares with nobody; nothing is in flight."
    Share: "X shares again and sends `offer r` with its next share revision."
    Unshare: "X ends the share and sends `withdraw r` at the same revision."
    DeliverOffer: "An offer reaches the enterprise, maybe late or again. It goes
      live only if it is newer than the live offer and the mark."
    DeliverWithdraw: "A withdrawal reaches the enterprise, maybe before its offer.
      It ends a live offer at or below its revision and records the mark."
    Leave: "X's leave finishes. The offer it holds ends and becomes the mark."
    Rejoin: "X joins the enterprise again; old messages are still in flight."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T07:17:41.708Z
  config: tla/services/enterprise/OfferDelivery.cfg
  modelDigest: 49549c0ac170fde7cb9875c5592f7b60a1c4a2aa98dfe1f6849558f7568740c0
  states: 92
  held:
    - TypeOK
    - NoWithdrawnOfferLive
    - OnlySentOffers
    - Witness
  broke: []
  unchecked: []
---
# Carry an organization's offers to the enterprise in any order

An offer is an organization's pointer that it shared something with a person
or a team (see [publication](org-publication.md)). The organization X makes
and withdraws its offers; the enterprise carries them, and accepts a need
from X only while it holds a live offer for it.

X numbers every offer and every withdrawal with its own share revision. The
messages can arrive late, out of order or twice, like publications. So the
enterprise keeps two numbers for each (organization, subject):

- the **live** offer revision, and
- the **mark**: the highest withdrawal it has seen.

## Who owns what

- **X** owns its share revisions and whether it shares now.
- **The enterprise** owns the live offer and the mark. Nothing else writes
  them.

## The offer

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Live: offer r, r above the mark
    Live --> Live: offer r, r above the live one
    Live --> Withdrawn: withdraw r, r at or above the live one
    None --> Withdrawn: withdraw r arrives first
    Withdrawn --> Live: offer r, r above the mark
    Withdrawn --> Withdrawn: offer r at or below the mark / dropped
    Withdrawn --> Withdrawn: withdraw r above the mark / mark raised
    Live --> Withdrawn: the leave finishes
```

An offer goes live only when its revision is above both the live offer and
the mark. A withdrawal at revision r ends a live offer at or below r and
raises the mark to r, even when it arrives before its offer. A finished
leave turns the live offer into the mark, so after X joins again, an old
offer still in flight is dropped. X then re-sends each share it still holds
with a new share revision; its resend at the old revision stays dropped.

With no live offer, the enterprise records a withdrawal only while X is held
(Joined or Leaving) and the subject could be offered, so X cannot grow the
record with made-up subjects. The model's leave is one step, so its
withdrawals need X Joined.

## Rules

- `NoWithdrawnOfferLive`: once a withdrawal or a leave has ended an offer at
  revision r, the enterprise never holds a live offer at r or below.
- `OnlySentOffers`: the enterprise never holds an offer X did not send.

## What the model shows

- **Removing the offer is not enough.** Without the mark, the withdrawal
  leaves nothing behind, and a replay of the same offer goes live again.
- **A withdrawal can come first.** Dropping a withdrawal that arrives
  before its offer lets the late offer go live.
- **A leave is a withdrawal.** Forgetting the offers a finished leave ends
  lets an old offer come back after X joins again.

## Bounded rule model

One organization, one subject, at most three share revisions. Every message
stays in flight forever, so each can be delivered again at any time. X may
leave and join again any number of times.

The model does not cover needs (see [publication](org-publication.md)),
team subjects, or offers from other organizations; each (organization,
subject) pair has its own live offer and mark, so one pair stands for all.
The guarantee holds within one enterprise record: the marks are not copied
into the enterprise of one a leave makes, or into another enterprise X joins
later.

## Negative controls and witnesses

`scripts/state-docs/probes/offer-delivery.mjs` turns off one guard at a
time.

| Probe | Expected to break |
| --- | --- |
| Forget a withdrawal once its offer is gone | `NoWithdrawnOfferLive` |
| Drop a withdrawal that arrives before its offer | `NoWithdrawnOfferLive` |
| Forget the offers a finished leave ends | `NoWithdrawnOfferLive` |
| Witness: a newer offer goes live after a withdrawal | `Witness` |
| Witness: X joins again after a leave ended the offer it still shares | `Witness` |
