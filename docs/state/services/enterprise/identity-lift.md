---
id: enterprise-identity-lift
title: "Sign a person in to an organization once the enterprise owns people"
kind: statechart
status: proposed
parent: enterprise
summary: "A first sign-in at an organization learns the enterprise's current
  revision: from a bind answer when its view does not list the sign-in pair, or
  from a refresh when it does. The enterprise binds only while its directory
  follower has caught up since it took over, and never a removed person. The
  organization admits the window only from a view at that revision or later
  that lists the person Active and says the follower is caught up, and makes
  the principal from the person id. Every request reads the view's standing.
  The organization keeps its view across a restart and keeps no binding or
  standing of its own."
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
    Follow: "The enterprise's directory follower applies the provider's truth in
      one write and records that it has caught up. A fact for a pair never bound
      makes its person."
    Takeover: "A new follower records, under its fence, that it is catching up."
    Remove: "An enterprise admin removes the person, finally."
    Bind: "A window signs in and the organization learns the enterprise's current
      revision: from a bind answer, or from a refresh when its view lists the
      pair."
    Apply: "The organization applies the enterprise's current view."
    Sweep: "The organization ends the session of a person its view has out."
    Admit: "The organization admits the window from a view at that revision or
      later that lists the person Active and says the follower is caught up."
    Request: "A request on the session; it reads the view's standing."
    Restart: "The organization restarts; it keeps its view."
---
# Sign a person in to an organization once the enterprise owns people

Before E3 each organization's registry held its hosted people: one row per
sign-in pair with a standing that mixed role and removal, the display name,
and a principal id hashed from the pair. After E3 the enterprise owns who a
person is (contracts section 1). The registry keeps the membership (whose
principal is the person id), its role and whether the organization ended
it; [who writes standing and role](person-facts.md) has its own page.

## Who owns what

- **The enterprise**: the binding from a sign-in pair to a person, the
  person's record, and whether its directory follower has caught up since it
  took over (a record field the follower writes under its fence).
- **The organization's registry**: the membership row and its principal.
- **The organization's view cache**: the signed view it last applied, kept
  across restarts in the leader's link store and checked again through
  `signer::receive` when loaded. Every read of a person's binding or
  standing at the organization is a read of that view.

## A first sign-in

```mermaid
stateDiagram-v2
    [*] --> Learn: identity token verified
    Learn --> Waiting: view lists the pair, refresh answers the current revision
    Learn --> Waiting: enterprise answers Bound(person, revision)
    Learn --> Refused: follower catching up, person removed, or authority unreachable
    Waiting --> Admitted: view at that revision or later lists the person Active, follower caught up
    Waiting --> Refused: view has the person out
    Admitted --> Ended: a request finds the person out, or the sweep does
```

The organization never mints a principal: it is the person id the
enterprise answered, so a person is the same principal in every
organization of the enterprise.

## Rules

- `PrincipalIsPerson`: the organization's principal for the pair is the
  person the enterprise bound it to, and it never made another.
- `AdmitOnlyListedActive`: a window is admitted only from a view that lists
  its person Active. A restarted organization holds its kept view; with no
  view it admits no one.
- `NoServeOut`: no request is served while the view has the person out.
  Requests check this themselves; the sweep only ends sessions sooner.
- `NoAdmitBehindProvider`: no window whose sign-in began after the current
  follower took over is admitted before the follower applied a removal the
  provider had made by then. A sign-in already under way when the follower
  is replaced is ordered before the takeover, which is the ordinary lag of a
  directory feed.

## What the model shows

- **Learn the current revision, even when the view lists the pair.** A
  member removed at the provider while the follower was down signs in again
  from an older view that still lists them, before the new follower's
  catching-up record reaches the organization.
- **Check the follower in the view.** The enterprise refusing binds is not
  enough: a pair the view lists never asks for a bind.
- **Check each request.** A session admitted at one revision while the sweep
  runs for the next survives the sweep; only a per-request check ends it.
- **Keep the view.** A gateway that restarts with no view and admits the
  members it already has lets back in a person it had applied a removal for.

## Bounded rule model

One organization, one sign-in pair, one window that signs in again after its
session ends, restarts at any time. The provider removes the pair and adds
it back; an enterprise admin removes the person once. Two organizations
binding at once is [the person lifecycle](person-lifecycle.md)'s
`OneBindingOnePerson`; view order and age are [the view](view.md)'s.
Revisions stop at 3.

## Negative controls and witnesses

`scripts/state-docs/probes/identity-lift.mjs` turns off one guard at a time.
Each control was also checked against every rule alone, with the healthy
guard removed: each breaks only the rule below.

| Probe | Expected to break |
| --- | --- |
| Make the principal from the sign-in pair instead of the person id | `PrincipalIsPerson` |
| Admit a pair the view lists without learning the enterprise's current revision | `NoAdmitBehindProvider` |
| Admit from a view that does not list the person Active | `AdmitOnlyListedActive` |
| Serve a request on the session alone, without the view's standing | `NoServeOut` |
| Admit while the view says the directory follower is catching up | `NoAdmitBehindProvider` |
| Keep no view across a restart and admit a member the organization already has | `AdmitOnlyListedActive` |
