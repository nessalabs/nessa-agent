---
id: enterprise-person-facts
title: "Keep what the provider says apart from what admins decide"
kind: statechart
status: proposed
parent: enterprise
summary: "An enterprise person record keeps what the identity provider says
  (listed or not, its role, its name and email), written only by the directory
  follower, apart from what an enterprise admin decided (Active, Suspended or
  Removed, and a chosen name), written only by admins. The standing and name a
  view carries are derived from both: an admin's suspension or removal always
  counts, and only an admin removes for good. The organization's registry alone
  writes a membership's role, from the provider's role only in an enterprise of
  one that takes it, and keeps a membership it ended ended."
sources:
  - docs/state/tla/services/enterprise/PersonFacts.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-identity.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/PersonFacts.tla
  config: tla/services/enterprise/PersonFacts.cfg
  steps:
    Provider: "The provider removes the person, adds them back, or changes their
      role where an organization reads it."
    Follow: "The follower writes the provider's fields, and nothing else."
    Admin: "An enterprise admin suspends, restores or removes the person."
    Apply: "The organization applies the view; its registry derives the role."
    End: "The organization's admin ends the membership locally."
    SetRole: "Where the organization owns roles, its admin sets one."
---
# Keep what the provider says apart from what admins decide

Before E3 one field held a hosted person's standing and role, and the
directory feed and the organization's admin both wrote it, so a feed fact
saying "member" re-opened a membership the admin had disabled. Moving that
field up to the enterprise as it is would move the bug with it: a provider
fact would undo an enterprise admin's suspension, and a provider-side
removal would be final. So each writer gets its own fields.

## Fields and writers

| Field | Writer |
| --- | --- |
| Provider listing (listed or not), provider role, provider name and email | the directory follower; the first bind for a source with no follower |
| Admin standing (Active, Suspended, Removed), admin name | enterprise admins |
| Effective standing and name (in the view) | derived by `view_for`: Removed if the admin removed; out if the admin suspended or the provider does not list; else Active. The admin's name, else the provider's |
| Membership role, ended locally | the organization's registry |

A follower write is an authority change that never meets the last-admin
rule. In an enterprise of one that takes the provider's role, the registry
writes a provider demotion as the provider's cause, which the organization's
own last-admin guard (IDP-010, for the organization admin's role writes)
does not refuse; the remedy for a provider that took out the last admin is
to list an admin again at the provider, or the gateway's local owner
recovery. `person.recoverAdmin` is for a served enterprise only.

## Rules

- `AdminDecisionHolds`: the standing derived for views is out while the
  admin's decision is not Active, and Removed exactly when the admin
  removed the person, whatever the provider says.
- `LocalEndHolds`: a membership the organization ended stays ended, whatever
  later views say.
- `RoleIsTheOrgs`: the role is the provider's as last applied only where the
  organization takes it (an enterprise of one), and the organization admin's
  otherwise; a provider fact never writes the registry.

## Bounded rule model

One person, already a member of one organization. The provider removes them,
adds them back and promotes or demotes them (only where an organization reads
the provider's role; elsewhere no organization reads it, and the model leaves
the provider's role out of what the organization reads); an enterprise admin suspends,
restores and removes. The organization is an enterprise of one that takes
the provider's role, or one of a served enterprise. Names follow the same
split as standing and are not modelled. Sessions are
[the sign-in page](identity-lift.md)'s. Revisions stop at 3.

## Negative controls and witnesses

`scripts/state-docs/probes/person-facts.mjs`; each control breaks only its
rule, also checked one rule at a time.

| Probe | Expected to break |
| --- | --- |
| Let the follower and enterprise admins write one standing field | `AdminDecisionHolds` |
| Let a view showing the person Active open a membership the organization ended | `LocalEndHolds` |
| Let a provider role fact write the organization's role directly | `RoleIsTheOrgs` |
| Take the provider's role in an organization of a served enterprise | `RoleIsTheOrgs` |

Witnesses: the provider adds the person back; an organization admin, or the
provider, makes them an admin; the provider alone has them out; the
organization ends the membership; an admin removes them; the provider
demotes an admin.
