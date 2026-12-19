---
id: enterprise-identity-lift
title: "Sign a person in to an organization once the enterprise owns people"
kind: statechart
status: proposed
parent: enterprise
summary: "A first sign-in at an organization asks the enterprise to bind the
  sign-in pair; the enterprise answers the person and the revision the binding
  stands at, never for a removed person, and from then on the organization
  carries that person, so the views it gets list them (an enterprise of one
  lists everyone). The organization admits the window only from a view at that
  revision or later that lists the person Active, and makes the principal from
  the person id. Every request reads the view's standing. The organization keeps
  its view across a restart and keeps no binding or standing of its own."
sources:
  - docs/state/tla/services/enterprise/IdentityLift.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-identity.md
  - crates/nessa-auth/src/application/identity_verifier.rs
  - crates/nessa-auth/src/application/session.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/IdentityLift.tla
  config: tla/services/enterprise/IdentityLift.cfg
  steps:
    Provider: "The provider removes the pair, or adds it back."
    Follow: "The enterprise's directory follower applies the provider's truth in one
      write. A fact for a pair never bound makes its person, whom no
      organization carries yet."
    Remove: "An enterprise admin removes the person, finally."
    Bind: "A window signs in. If the view lists the pair it waits for that view;
      otherwise the enterprise binds the pair, answers person and revision, and
      the organization carries the person from then on."
    Apply: "The organization applies the enterprise's current view."
    Publish: "The organization publishes its members."
    Sweep: "The organization ends the session of a person its view has out."
    Admit: "The organization admits the window from a view at that revision or later
      that lists the person Active."
    Starve: "A sign-in finds that no view will ever list its Active person."
    Request: "A request on the session; it reads the view's standing."
    Restart: "The organization restarts; it keeps its view."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T02:48:56.669Z
  config: tla/services/enterprise/IdentityLift.cfg
  modelDigest: 855ed8941bf89ba725b4a033bc90008a239d2ef560d9a0264786fe9cb5326a3d
  states: 1416
  held:
    - TypeOK
    - PrincipalIsPerson
    - AdmitOnlyListedActive
    - NoServeOut
    - NoBindForRemoved
    - RemovalReachesView
    - FirstSignInListed
    - Witness
  broke: []
  unchecked: []
---
# Sign a person in to an organization once the enterprise owns people

Before E3 each organization's registry held its hosted people: one row per
sign-in pair with a standing that mixed role and removal, the display name,
and a principal id hashed from the pair. After E3 the enterprise owns who a
person is (contracts section 1). The registry keeps the membership (whose
principal is the person id), its role and whether the organization ended
it; [who writes standing and role](person-facts.md) has its own page, and
[a sign-in while the directory follower is behind](sign-in-catch-up.md)
another.

## Who owns what

- **The enterprise**: the binding from a sign-in pair to a person, the
  person's record, and which organizations carry the person (bound them, or
  kept them through a join or leave). `view_for` alone decides whom a view
  lists to an organization: everyone in an enterprise of one, otherwise the
  people the organization carries, whether or not it has published them yet.
- **The organization's registry**: the membership row and its principal.
- **The organization's view cache**: the signed view it last applied, kept
  across restarts in the leader's link store and checked again through
  `signer::receive` when loaded. Every read of a person's binding or
  standing at the organization is a read of that view.

## A first sign-in

```mermaid
stateDiagram-v2
    [*] --> Learn: identity token verified
    Learn --> Waiting: view lists the pair
    Learn --> Waiting: enterprise answers Bound(person, revision), the organization now carries the person
    Learn --> Refused: person removed, or authority unreachable for a pair the view does not list
    Waiting --> Admitted: view at that revision or later lists the person Active
    Waiting --> Refused: view has the person out
    Admitted --> Ended: a request finds the person out, or the sweep does
```

The organization never mints a principal: it is the person id the
enterprise answered, so a person is the same principal in every
organization of the enterprise.

## Rules

- `PrincipalIsPerson`: the organization's principal for the pair is the
  person the enterprise bound it to, and it never made another.
- `AdmitOnlyListedActive`: a window is admitted only for a person the
  enterprise listed Active to the organization at the revision of the view
  it admits from (the model writes the enterprise's truth down at each
  revision, apart from the view). A restarted organization holds its kept
  view; with no view it admits no one.
- `NoServeOut`: no request is served while the view has the person out.
  Requests check this themselves; the sweep only ends sessions sooner.
- `NoBindForRemoved`: no organization comes to carry a person after an
  admin removed them.
- `RemovalReachesView`: once the organization holds a view at or after an
  admin's removal, that view has the person out.
- `FirstSignInListed`: a bound, Active person's sign-in always has a view to
  wait for.

## What the model shows

- **List whom the organization carries, not whom it published.** A view
  that lists only published members never lists a first sign-in, because
  the organization publishes a member only after admitting them.
- **Check each request.** A session admitted at one revision while the sweep
  runs for the next survives the sweep; only a per-request check ends it.
- **Keep the view.** A gateway that restarts with no view and admits the
  members it already has lets back in a person it had applied a removal for.
- **Derive standing from the admin's decision too.** A view that carries
  only the provider's listing lets a removed person back in.

## Bounded rule model

One organization of an enterprise of one or of a served enterprise, one
sign-in pair, one window that signs in again after its session ends,
restarts at any time. The provider removes the pair and adds it back; an
enterprise admin removes the person once. Two organizations binding at once
is [the person lifecycle](person-lifecycle.md)'s `OneBindingOnePerson`;
view order and age are [the view](view.md)'s. Revisions stop at 3.

## Negative controls and witnesses

`scripts/state-docs/probes/identity-lift.mjs` turns off one guard at a time.
Each control was also checked against every rule alone, with the healthy
guard removed: each breaks only the rules below.

| Probe | Expected to break |
| --- | --- |
| Make the principal from the sign-in pair instead of the person id | `PrincipalIsPerson` |
| List only published members in a served enterprise's view | `FirstSignInListed` |
| Admit from a view that does not list the person Active | `AdmitOnlyListedActive` |
| Serve a request on the session alone, without the view's standing | `NoServeOut` |
| Hold no view after a restart and admit a member the registry already has | `AdmitOnlyListedActive` |
| Answer a bind for a removed person | `NoBindForRemoved` |
| Leave an admin's removal out of the standing a view carries | `RemovalReachesView` (and `AdmitOnlyListedActive`: the removed person is admitted) |

Witnesses: a window is admitted, also in a served enterprise; a window signs
in again after its principal was made; a view lists a person who is out; a
restarted organization keeps its view; the follower makes a person no
organization carries yet.
