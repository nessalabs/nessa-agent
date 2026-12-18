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
    Provider: "The provider removes the person, adds them back, or makes them an admin."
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
rule: a provider can take out the last admin, and `person.recoverAdmin`
covers that outcome.

## Rules

- `AdminDecisionHolds`: an admin's suspension or removal counts whatever the
  provider later says.
- `LocalEndHolds`: a membership the organization ended stays ended, whatever
  later views say.
- `RoleIsTheOrgs`: the role is the provider's as last applied only where the
  organization takes it (an enterprise of one), and the organization admin's
  otherwise; a provider fact never writes the registry.

## Bounded rule model

One person, already a member of one organization. The provider removes them,
adds them back and makes them an admin; an enterprise admin suspends,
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
