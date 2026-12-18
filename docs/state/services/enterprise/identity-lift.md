---
id: enterprise-identity-lift
title: "Sign a person in to an organization once the enterprise owns people"
kind: statechart
status: proposed
parent: enterprise
summary: "A first sign-in at an organization looks its sign-in pair up in the
  view the organization holds and, if the view does not list it, asks the
  enterprise to bind it. The enterprise binds only once its directory follower
  has caught up, and answers the person and the revision it is bound at. The
  organization admits the window only once its view is at least that revision
  and lists the person Active, and makes the principal from the person id. The
  organization's registry keeps the membership, its role and whether the
  organization ended it; it keeps no binding and no standing."
sources:
  - docs/state/tla/services/enterprise/IdentityLift.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-identity.md
  - crates/nessa-auth/src/application/identity_verifier.rs
  - crates/nessa-auth/src/adapters/local/registry/external.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/IdentityLift.tla
  config: tla/services/enterprise/IdentityLift.cfg
  steps:
    Provider: "The provider removes the pair, or makes it an admin."
    Follow: "The enterprise's directory follower applies the provider's truth in
      one write: standing and the provider's role, never an organization's
      role. A fact for a pair never bound makes its person."
    Takeover: "The directory follower is replaced; the new one has not caught up."
    Admin: "An enterprise admin suspends or restores the person."
    Bind: "A window signs in. The organization finds the pair in its view, or asks
      the enterprise, which answers the person and its revision once its
      follower has caught up."
    Apply: "The organization applies the enterprise's current view. A view that
      takes the person out ends their sessions. The registry derives the role."
    Admit: "The organization admits the window once its view is at the bind's
      revision or later, shows the person Active, and its membership is not
      ended. The first admission makes the principal from the person id."
    End: "The organization's admin ends the membership locally."
    SetRole: "In a served enterprise, the organization's admin sets the role."
---
# Sign a person in to an organization once the enterprise owns people

Before E3, each organization's registry held its hosted people: one row per
sign-in pair with a standing that mixed role and removal (`admin`, `member`,
`removed`), the display name, and a principal id hashed from the pair. After
E3 the enterprise owns who a person is (contracts section 1), and the
registry keeps only what the organization decides.

## Who owns what

- **The enterprise**: the binding from a sign-in pair to a person id, the
  person's standing (Active, Suspended, Removed), name, verified email, the
  provider's role for them, and the directory follower's position.
- **The organization's registry**: the membership row for that person (its
  principal is the person id), its role, and whether the organization ended
  it locally. It also keeps the roster invites and the newest token time for
  a token-claim role.
- **The organization's view cache**: the signed view it last applied. Every
  read of a person's standing, name or binding at the organization is a read
  of that view.

## A first sign-in

```mermaid
stateDiagram-v2
    [*] --> Resolve: identity token verified
    Resolve --> Waiting: view lists the pair (person, view revision)
    Resolve --> Binding: view does not list it
    Binding --> Waiting: enterprise answers Bound(person, revision)
    Binding --> Refused: enterprise not caught up, or unreachable (retry later)
    Waiting --> Admitted: view at that revision or later, person Active, membership not ended
    Waiting --> Refused: view shows the person Suspended or Removed, or the membership ended
    Admitted --> Ended: a view that takes the person out is applied, or the org admin ends the membership
```

The organization never mints a principal. The principal is the person id
the enterprise answered, so the same person is the same principal in every
organization of the enterprise, and the organization keeps no map from a
sign-in pair to anyone.

## Roles

- **Enterprise of one, provider role source**: the registry turns the
  provider's role in the view into the membership role each time it applies
  a view. This is today's behavior for WorkOS, Cognito and token claims.
- **Served enterprise**: the provider's role is ignored; only the
  organization's admin sets roles (`person.setRole`).

The enterprise never writes a role, and a directory fact never reaches the
registry directly.

## Rules

- `PrincipalIsPerson`: the organization's principal for the pair is the
  person the enterprise bound it to, and it never made a second one.
- `NotServedOut`: no window is served while the applied view has the person
  Suspended or Removed.
- `LocalEndHolds`: a membership the organization ended has no session and
  stays ended, whatever later views say.
- `RoleIsTheOrgs`: the role is the provider's as last applied in an
  enterprise of one, and the organization admin's in a served enterprise.
- `NoStaleBind`: no bind is answered while the provider removed the pair and
  the follower had not caught up since it took over.
- `NoRemovedSignIn`: a window whose bind answered a removed person is never
  admitted, whatever older view the organization still holds.

## What the model shows

- **Wait for the bind's revision.** A bind answers from the enterprise's
  current record; the organization's view may be older and not list the
  person, or list them Active. Admitting from that view lets a person the
  directory already removed sign in.
- **Admit from the view, not from a copy.** A standing copied into the
  registry at first sign-in stays Active after the view removes the person.
- **A view that says Active does not reopen what the organization ended.**
  Before E3 one writer set both standing and membership state, so a feed
  fact saying "member" reactivated a membership; now the two have different
  owners.
- **Catch up before binding.** A new follower that binds before applying the
  provider's backlog binds a person the provider has removed.

## Bounded rule model

One organization, one sign-in pair and one window that can sign in again
after its session ends. Two organizations binding at once is
[the person lifecycle](person-lifecycle.md)'s `OneBindingOnePerson`. The
provider removes the pair or makes it an admin once each; an enterprise admin
suspends and restores. The deployment is an enterprise of one or a served
enterprise, chosen at the start. Views are applied in order; older views are
[the view](view.md)'s. Revisions stop at 3.

## Negative controls and witnesses

`scripts/state-docs/probes/identity-lift.mjs` turns off one guard at a time.

| Probe | Expected to break |
| --- | --- |
| Let the organization mint its own principal for a pair its view does not list | `PrincipalIsPerson` |
| Admit a first sign-in from a view older than its bind | `NoRemovedSignIn` |
| Admit from the standing copied at first sign-in instead of the view | `NotServedOut` |
| Keep sessions when an applied view takes the person out | `NotServedOut` |
| Let a view showing the person Active open a membership the organization ended | `LocalEndHolds` |
| Let a provider role fact write the organization's role directly | `RoleIsTheOrgs` |
| Take the provider's role in an organization of a served enterprise | `RoleIsTheOrgs` |
| Bind before a new directory follower has caught up | `NoStaleBind` |
