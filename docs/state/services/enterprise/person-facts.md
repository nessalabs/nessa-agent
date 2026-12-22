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
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T02:54:39.118Z
  config: tla/services/enterprise/PersonFacts.cfg
  modelDigest: 12f8644c565805892f1a8ee76ffc7a38cd400b3335803046b92c54a13f649933
  states: 1162
  held:
    - TypeOK
    - AdminDecisionHolds
    - LocalEndHolds
    - RoleIsTheOrgs
    - LastAdminKept
    - Witness
  broke: []
  unchecked: []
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
| Provider listing (awaited, listed or delisted), provider role, provider name and email | the directory follower; the first bind for a source with no follower |
| Admin standing (Active, Suspended, Removed), admin name | enterprise admins |
| Effective standing and name (in the view) | derived by `view_for`: Removed if the admin removed; out if the admin suspended or the provider does not list; else Active. The admin's name, else the provider's |
| Awaits its first listing (in the view) | derived by `view_for`: the admin has them Active and the follower has never listed them: a sign-in, a join or an invited person's fact made the record |
| Membership role, ended locally | the organization's registry |

Awaited and delisted both have the person out, and the model treats them as
one: not listed. Sign-in tells them apart. A person who awaits their first
listing is asked to try again, and the follower is nudged. A person the
provider delisted, or an admin suspended, is refused. No follower write brings
a person back to awaited, and a fact saying "not listed" about a person who
was never listed (an invitation not yet accepted) leaves them awaited. A
source with no follower lists everyone it holds, so after a switch to a
follower on the same issuer, a person its first list leaves out is delisted.

A follower write is an authority change that never meets the last-admin
rule, so the follower's cursor always advances. The role is the
organization's write: in an enterprise of one that takes the provider's
role, a provider demotion of the organization's last admin is not written
(contracts rule 7, IDP-010); the registry keeps the admin, records the
provider's role it did not apply, and writes it once another admin exists.
A provider that stops listing the last admin leaves them out (standing is
the enterprise's); the remedy is to list them again at the provider, or
the gateway's local owner recovery. `person.recoverAdmin` is for a served
enterprise only.

## Rules

- `AdminDecisionHolds`: every view the organization applies at or after an
  admin's decision has the person out while that decision is not Active,
  and Removed exactly when the admin removed them, whatever the provider
  says.
- `LocalEndHolds`: a membership the organization ended stays ended, whatever
  later views say.
- `RoleIsTheOrgs`: the role is the provider's as last applied only where the
  organization takes it (an enterprise of one), and the organization admin's
  otherwise; a provider fact never writes the registry.
- `LastAdminKept`: the organization's last admin stays an admin (contracts
  rule 7): a provider demotion of the last admin is not written; the
  registry keeps the admin and records why.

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
rule, also checked one rule at a time, except that a follower writing the
role directly also demotes the last admin (`LastAdminKept`).

| Probe | Expected to break |
| --- | --- |
| Let the follower and enterprise admins write one standing field | `AdminDecisionHolds` |
| Let a view showing the person Active open a membership the organization ended | `LocalEndHolds` |
| Let a provider role fact write the organization's role directly | `RoleIsTheOrgs` |
| Take the provider's role in an organization of a served enterprise | `RoleIsTheOrgs` |
| Write a provider demotion of the organization's last admin through | `LastAdminKept` |

Witnesses: the provider adds the person back; an organization admin, or the
provider, makes them an admin; the provider alone has them out; the
organization ends the membership; an admin removes them; the registry
keeps its last admin against a provider demotion.
