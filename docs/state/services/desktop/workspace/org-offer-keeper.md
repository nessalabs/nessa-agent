---
id: desktop-workspace-org-offer-keeper
title: Link the Mac to an organization and keep its offers
kind: statechart
status: implemented
sourceRevision: "adefd1ec68e9e65978ffa7951b647ab1b2c24f0d"
parent: desktop-workspace
summary: The window links its Mac to an organization it is signed in to, and
  keeps one offer on the organization's gateway for each of the organization's
  people and teams the Mac shares something with. The Mac owns its link and its
  shares; the organization owns the offers. The window reads both on every run,
  changes the difference, and runs again after any change, so a change made from
  an old read is always checked against fresh reads.
sources:
  - docs/state/tla/services/desktop/workspace/OrgOfferKeeper.tla
  - src/desktop/org-link/model/offer-plan.ts
  - src/desktop/org-link/model/mac-link.ts
  - src/desktop/org-link/application/offer-keeper.ts
  - src/desktop/org-link/application/link-mac.ts
  - src/desktop/org-link/ui/mac-organization.tsx
  - src/desktop/org-link/ui/org-link-context.tsx
  - src/desktop/shares/adapters/shares-gateway.ts
  - crates/nessa-gateway-people/src/linking/link.rs
  - crates/nessa-gateway-people/src/attest/offers.rs
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks: {}
model:
  spec: tla/services/desktop/workspace/OrgOfferKeeper.tla
  config: tla/services/desktop/workspace/OrgOfferKeeper.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T05:33:06.174Z
  config: tla/services/desktop/workspace/OrgOfferKeeper.cfg
  modelDigest: d73265c3b47b6279943150b7e3606fdacc8ceb34de78e0f3cea7c6682b5fe636
  states: 1739
  held:
    - TypeOK
    - Bounded
    - Settled
    - UnlinkedOffersNothing
    - LinkedOnlyByPerson
  broke: []
  unchecked: []
---
# Link the Mac to an organization and keep its offers

A person shares a chat on their own Mac with a teammate in an organization.
The teammate reaches the chat through the organization's relay, and their
window finds it through an offer: a pointer the organization's gateway keeps,
naming the Mac and who the work is shared with. The organization never sees
the chat. The Mac decides every read
([bridge a teammate's window](../../auth/auth-guest-bridge.md)).

This page covers the person's side: linking the Mac, and keeping those offers.

## Who owns what

| Fact | Owner | How the window learns it |
| --- | --- | --- |
| Whether the Mac is linked, and to which organization | the Mac (`organization.getLink`) | read on each keeper run and when Devices opens |
| Which of the organization's people and teams hold a live share on the Mac | the Mac (`organization.getLink` `sharedWith`, read with the link) | read on each keeper run |
| The Mac's key, which offers name | the Mac (`organization.getLink` `gatewayKey`) | read on each keeper run |
| Which organizations the window is signed in to | the gateway registry (`organizations()`: remote entries whose credential is a hosted sign-in) | asked on each run |
| The organization's name, keys and relay | the organization's gateway (`organization.listKeys`) | read on each run and when Devices opens, only when the gateway advertises `organization.listKeys` and `organization.attestGateway` in `ConnectionReady.methods` |
| The person's offers | the organization's gateway (`shareOffers.list {sent: true}`) | read on each keeper run, only when the gateway advertises `shareOffers.list`, `shareOffers.create` and `shareOffers.revoke` in `ConnectionReady.methods` |

The window keeps none of these between runs.

## Linking

Devices shows an Organization section under the Mac once the window is
signed in to an organization (Add device › Organization) or the Mac holds a
link. Not linked, it offers "Link to *name*…", which asks first, showing the
organization's name, the first 16 hex digits of its key and its relay. Link
asks the Mac for a fresh possession proof for the person the window is on
the organization's gateway (`organization.proveGateway`), has the organization register
the Mac to them (`organization.attestGateway`), and gives the Mac that registration
(`organization.link`). Unlink (`organization.unlink`) asks first, since it ends every share
with the organization's people and teams. After either, the section reads the
Mac again, whatever the answer, and asks the keeper to run.

A registration lasts 30 days. The Mac says from when its link is due for
renewal (`renewFromMs`, half its life gone). A keeper run that finds the Mac
linked to an organization the window is signed in to, past that point, links
again with a fresh proof. A renewal that fails is logged and the run still
keeps the offers in step. The renewal names the link it renews
(`renews`, that link's `registeredUntilMs`), and the Mac takes it only while
that same link is held, deciding under the same lock as every other link
change. A person who unlinks while a renewal is on its way stays unlinked:
the renewal is refused `revision_moved` and the run carries on from a
fresh read of the Mac.

## The keeper

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> ReadMac: asked (open, focus, 30 s, organizations change, link, unlink, a share change)
    ReadMac --> ReadOffers: organization.getLink, then organization.listKeys per organization
    ReadOffers --> Change: shareOffers.list {sent}
    Change --> Change: post one missing offer, or withdraw one extra
    Change --> ReadMac: asked meanwhile, or this run changed something
    Change --> Idle: nothing changed and nothing asked
```

For each organization the window is signed in to, what is wanted is the
Mac's `sharedWith` if the Mac is linked to that organization, and nothing
otherwise. The plan (`offerPlan`) only looks at offers naming the Mac's key:

- post an offer for each wanted subject with none, once each, with a fresh
  request id, the link's relay and the Mac's name;
- withdraw each offer for a subject not wanted, and every one but the oldest
  (by posting time, then id, so every window keeps the same one) for a subject
  that is.

`sharedWith` holds at most 128 subjects. When more hold a live share, the Mac
says so (`sharedWithComplete: false`), and a subject missing from the list may
still hold one. Such a partial read only posts and drops duplicates: it never
withdraws an offer for a subject it did not list.

A withdrawal another window already made answers `offer_not_found`, which is
not a failure. A refused post (the subject left the organization, the sender
holds the most offers allowed) is logged and tried again next run.

One run goes at a time. Asking during a run makes one more run after it. A
run that changed anything runs again, at most four times in a row, so the
last change made from an old read is checked against fresh reads. Two windows
of the same person can both post for one subject. The next run of either one
withdraws the newer offer.

## Model

`OrgOfferKeeper.tla` has one subject, two windows, one change by the
person (share, stop sharing, link or unlink), and one renewal that reads the
link and later reaches the Mac. The windows run periodically,
read the Mac, read the organization, then post or withdraw one offer per step
from those reads. Its invariants:

- **Bounded**: the organization never keeps more offers for a subject than
  there are windows.
- **Settled**: once no window runs or is asked to run, the organization offers
  exactly what the Mac wants, once each.
- **UnlinkedOffersNothing**: once the windows are quiet and the Mac is
  unlinked, nothing from it is offered.
- **LinkedOnlyByPerson**: the Mac is linked only while the person last chose
  it, so no renewal undoes an unlink.

Six negative controls (`scripts/state-docs/probes/org-offer-keeper.mjs`)
each remove one guard, and each breaks a rule:

- not running again after a change
- keeping duplicates
- acting on an old read of the offers
- posting again from one read
- wanting the shares while unlinked
- taking a renewal whichever link is held

The model has one subject because subjects do not interact. `offer-plan.test.ts`
covers several subjects and offers from other gateways, and
`offer-keeper.test.ts` covers the loop with two keepers racing.
