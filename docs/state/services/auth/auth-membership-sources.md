---
id: auth-membership-sources
title: "One membership model for every identity provider"
kind: statechart
status: proposed
parent: auth
summary: "Nessa keeps one model of a hosted person: who they are (issuer and
  subject), their standing (admin, member, removed) and their name. An identity
  provider adapter maps its own shapes onto it. Who decides the standing is one
  of three sources: the provider's event feed, the provider's member list, or an
  invite list Nessa keeps itself, so any OpenID Connect provider can be invite
  only."
sources:
  - docs/state/tla/services/auth/MembershipSources.tla
  - docs/state/services/auth/auth-hosted-sign-in.md
  - docs/state/services/auth/auth-directory-feed.md
  - crates/nessa-auth/src/application/identity_verifier.rs
  - crates/nessa-auth/src/application/directory_feed.rs
  - crates/nessa-auth/src/application/hosted_people.rs
  - crates/nessa-auth/src/application/contract_tests.rs
  - crates/nessa-auth/src/domain/email.rs
  - crates/nessa-auth/src/adapters/oidc/mod.rs
  - crates/nessa-auth/src/adapters/listing/mod.rs
  - crates/nessa-auth/src/adapters/local/registry/external.rs
  - crates/nessa-auth/src/adapters/local/registry/roster.rs
diagramLinks: {}
model:
  spec: tla/services/auth/MembershipSources.tla
  config: tla/services/auth/MembershipSources.cfg
  steps:
    AdminInvite: "Roster: an admin invites the person's email with a role."
    AdminSetRole: "Roster: an admin changes an active member's role."
    AdminRemove: "Roster: an admin removes the person, or withdraws their invite."
    BindRead: "Roster: a person with no active standing signs in; the leader reads
      the invite their verified email matches."
    BindWrite: "Roster: the leader makes them a member with the invite's role and
      uses the invite up, only if the invite and their standing are as it read."
    Change: "Listing: the provider changes the membership (removed, then admin again)."
    Poll: "Listing: a process that believes it leads reads the member list and it
      differs from the one the registry holds."
    Confirm: "Listing: the leader reads the member list and it is the one the
      registry holds."
    WriteList: "Listing: that process writes the whole list in one registry write,
      refused below the fence or when the stored list changed since it read."
    Stop: "The leader stops; it may still hold reads it will try to write."
    Takeover: "Another process takes the lease at the next epoch and raises the
      registry's fence."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T09:02:12.586Z
  config: tla/services/auth/MembershipSources.cfg
  modelDigest: 161e6cccb9e8568bb9323419492d0778a0b2521ccfb41d3d24ea55bc93060d41
  states: 1348
  held:
    - TypeOK
    - RosterFollowsAdmin
    - OneInviteOneMember
    - RegistryIsTheList
    - ListingNeverRegresses
    - NoDeposedWrite
    - Witness
  broke: []
  unchecked: []
---
# One membership model for every identity provider

A hosted org gateway lets people sign in through an identity provider ([hosted sign-in](auth-hosted-sign-in.md)). Providers differ: WorkOS names the organization in a claim and publishes an event feed; Amazon Cognito has no organization claim, sends groups as a list and can only list its users; a plain OpenID Connect provider (Google, Okta, Entra, Keycloak) may offer nothing but tokens. Nessa must not care. This page says what Nessa's own model is, what an adapter has to map onto it, and who decides a person's standing for each kind of provider.

## Nessa's model

| Nessa fact | What it is | An adapter supplies it from |
|---|---|---|
| Person | (issuer, subject). Never an email, never a provider-specific id. The Nessa principal is derived from that pair, so one subject is always one principal. | the token's `iss` and `sub` |
| Tenancy | Does this token belong to this deployment? | either a claim that must equal the deployment's organization (`Tenancy::Claim`), or nothing, when the issuer and client are used by this deployment alone (`Tenancy::WholeIssuer`: a Cognito pool, a dedicated Okta app) |
| Role | admin or member. Anything unknown is member. | a claim that is one string or a list of strings; admin when any value equals the admin value. Read only where the source is `Token`, or to create a person the `Feed` has not written yet; every other source owns the role itself |
| Profile | first display name and verified email, both optional | `name` (then `preferred_username`); `email` only under the deployment's email rule below. A member list or a feed fact may carry the same profile |
| Scopes | what clients ask the provider for | a setting per provider preset; `openid` always. `offline_access` is asked only of providers that need it for a refresh token |
| Standing | admin, member or removed, with the evidence of each change | the membership source below |

The verifier returns an `ExternalIdentity` with these facts and nothing vendor-specific.

**Names.** A hosted person's first name comes from the invite, else from the provider's profile, and is written only while the person has no name. After that only an admin renames them ([names](auth-person-names.md), amended: the first name of a hosted person may come from the invite or the provider).

**Email rule.** An email counts only when the token says `email_verified` is true. A provider preset may declare that its `email` claim is always verified (`EmailTrust::Issuer`), and only for an issuer this deployment controls. Emails are compared after trimming and ASCII lower-casing; an address with other characters must match exactly.

## Who decides standing

Exactly one source owns a person's standing on a deployment (`MembershipSource`, which replaces `RoleOwner`):

| Source | When | Add or remove a person | A sign-in by someone with no row | How fast a removal lands |
|---|---|---|---|---|
| `Feed` | the provider publishes ordered membership events (WorkOS) | at the provider | creates them from the token, guarded as today | feed poll + 1 s ([directory feed](auth-directory-feed.md)) |
| `Listing` | the provider can list current members (Cognito, any provider with a users API) | at the provider, or from Nessa when the adapter can manage people (`MemberManagement`) | never creates: it nudges the follow loop and answers "try again" | time to read the list twice + listing interval + 1 s |
| `Roster` | the provider only signs people in | in Nessa: an admin invites an email | let in only by a waiting invite for their verified email | at once: it is a registry write |
| `Token` | the provider's tokens name the organization and there is no directory | at the provider | creates them from the token | one token lifetime |

Composition refuses to start with a combination that cannot be safe:

- `Token` needs `Tenancy::Claim`. With `Tenancy::WholeIssuer` and no directory the source must be `Roster`, or anyone with an account at that issuer would be a member.
- `Roster` needs the `email` scope and an email rule.
- `Listing` with `Tenancy::WholeIssuer` makes every user of the pool a member, so the pool must not allow self sign-up. The Cognito stack turns it off.

When a deployment's source changes, a stored cursor of another kind counts as expired and the first poll reconciles.

### Roster: Nessa keeps the invite list

An admin invites an email with a role and optionally a name. Invites are unique per normalised email and lapse after 14 days. The first sign-in whose token carries that email under the email rule uses the invite up: in one write the subject gets its row, principal, membership and credential, with the invite's role and name. From then on the person is found by (issuer, subject); their email no longer matters, and the token's role claim is never read.

Removing a member is one registry write, and their open sockets close at the next one-second re-check. A removed person comes back in one of two ways, and never by a token alone:

- an admin restores them by their Nessa person id (the same subject, so the same principal, groups and shares);
- an admin invites their email again and the same subject signs in.

A different subject that signs in with an invited email is a new person with a new principal, even when an earlier person held that address. An invite never hands one person's work to another.

The first admin of a roster deployment is an invite the deployment's settings name (`NESSA_IDENTITY_FIRST_ADMIN`), stored at start while the roster has no hosted person and no invite. The operator credential can always invite again if every admin is removed.

```mermaid
stateDiagram-v2
    [*] --> Unknown
    Unknown --> Unknown: sign-in with no invite / refused
    Unknown --> Active: sign-in [verified email matches a waiting invite, unchanged since read] / new row, invite used up
    Active --> Active: admin changes the role
    Active --> Removed: admin removes / sockets close at the next re-check
    Removed --> Removed: sign-in with no invite / refused
    Removed --> Active: admin restores the person
    Removed --> Active: sign-in by the same subject [waiting invite matches] / same principal, invite used up
```

### Listing: the provider's member list

A provider that can only list its members has no event order to follow. The leader reads the whole list on the listing interval (5 s by default; the feed's 1 s poll does not apply) and reduces it to a digest. When the digest equals the one stored, nothing is written. When it differs, the leader reads the list a second time and writes only a list it read twice the same, because a list read over several pages while it changes can miss a member. The write sets listed people's role and name, removes every other hosted person, and stores the cursor `list:<digest>`; its evidence says `Listing`, with the acting admin when a managed action caused it. `ListingFeed` wraps any `MemberList` port as a `DirectoryFeed`, so the follow loop and the registry writes are the ones the event feed uses.

Two rules keep the loop the only writer of standing:

- **A sign-in never creates standing.** A person the list has not shown yet gets "try again" and a nudge to the loop. Otherwise a person created and deleted between two polls could sign in with a token that still verifies, and no later poll would remove them, because the digest never changed.
- **A new leader claims the registry before it reads or serves.** The registry's fence rises only when a write lands, and a leader that finds the list unchanged writes nothing. A list can return to an earlier content, so "the stored cursor is the one I read" does not stop a paused old leader's stale list. The new leader therefore writes its epoch first (`ExternalMembers::claim`); from then on the old leader's writes are refused.

When the adapter can manage people, an admin's invite or removal in Nessa is a call to the provider followed by a nudge to the loop. The action shows up in the next list.

If the list cannot be read when a leader starts, no hosted person is admitted until it can.

## In the code

| Fact | Owner |
|---|---|
| Which source a deployment has | composition. It puts the one `MembershipSource` value in every sign-in's `Admission` and every admin action's `HostedAct`; the store keeps no copy and refuses a roster action whose `HostedAct` names another source (`HostedPeopleError::NotRoster`). |
| "The list has not shown this person" | the store answers `Admitted::Unlisted` and writes nothing; `HostedCredentials` turns it into "try again" and calls the `ListingNudge` port composition gave it. A person the list removed is refused as inactive, like any removed person, and gets no nudge. |
| The fence | `ExternalMembers::claim(epoch)` is one registry write that raises it; `FollowDirectory::claim` is what the follow loop calls before its first poll and before sign-ins are admitted. Claiming the epoch already held writes nothing. |
| A waiting invite | `ExternalState.invites` in the registry, written only by `HostedPeople` (`invite`, `withdraw`, `seed_first_admin`) and used up by the sign-in that binds it. The binding's evidence names the invite's email as cause and whoever invited as initiator: the admin, or the deployment for the first admin. A lapsed first-admin invite is stored again at the next start, since an empty roster has no other way in but the operator credential. |
| A member list's cursor | `ListingFeed`: `list:` and the SHA-256 of the members sorted by subject, each field length-prefixed. A list that names a subject twice is refused. A read costs one listing; a change costs two more that must agree, tried three times before the poll fails. The feed reads its own `Clock` because `DirectoryFeed::read` carries no time. |
| A name a list or fact carries | the person's row (`ExternalPerson.display_name`). It becomes the principal's name only at a sign-in, and only while the principal has none. |

## Settings

A hosted gateway's provider is deployment configuration: the `NESSA_IDENTITY_*` settings, written by whatever deploys it (the AWS stack writes them from its own outputs). There is no in-app provider switch. What changes is that a setting names a preset, and the preset supplies the mapping, so nobody writes claim names by hand:

| `NESSA_IDENTITY_PROVIDER` | Tenancy | Role | Scopes | Source |
|---|---|---|---|---|
| `oidc` | `NESSA_IDENTITY_ORGANIZATION_CLAIM` when `NESSA_IDENTITY_ORGANIZATION` is set, else whole issuer | `NESSA_IDENTITY_ROLE_CLAIM` (string or list) | `openid profile email offline_access`, or `NESSA_IDENTITY_SCOPES` | `Token` with an organization, else `Roster` |
| `workos` | `org_id` | feed | `openid profile email offline_access` | `Feed` |
| `cognito` | whole issuer | the `cognito:groups` list | `openid profile email` | `Listing`, managed (`NESSA_IDENTITY_USER_POOL_ID`) |

`NESSA_IDENTITY_MEMBERS=roster` selects the roster for any preset whose provider only signs people in.

## Model

`MembershipSources.tla` checks the two new sources against the registry guards, with one leader change and a paused old leader that can still write what it read. In the roster scenario two subjects hold the invited email and a third holds another.

| Rule | Meaning |
|---|---|
| `RosterFollowsAdmin` | a subject is a member only with the role the admin held for them when they were let in and has not taken back since; a waiting invite is the admin's last word; a subject whose email was never invited is never a member |
| `OneInviteOneMember` | one invite lets one subject in, once |
| `RegistryIsTheList` | with a listing, the registry's standing is exactly the list it last wrote |
| `ListingNeverRegresses` | the registry never goes back to a member list older than one it was already known to agree with |
| `NoDeposedWrite` | no write from a process that no longer leads lands once the leader serves |

Negative controls (`scripts/state-docs/probes/membership-sources.mjs`): a token alone making a member lets the uninvited subject in; a binding that lands although the invite was withdrawn since it was read lets a subject in against the admin's word; an invite that is not used up lets a second subject in; a new leader that serves before it claims lets a paused leader's write land, and lets its stale list overwrite a newer one; a sign-in that creates a person under a listing leaves a member the list does not show.

The model leaves out token verification, the email comparison and invite expiry (unit tests), the event feed (its own model), the second list read, an admin restoring a person, and the delay between a managed action at the provider and the next list. It checks a bounded abstraction, not the code.

## Provider conformance

Every adapter runs one suite (`identity_provider_contract`, feature `contract-tests`) against a fake of its provider: a member signs in; an admin is an admin; an unknown role is a member; a token for another tenant is refused; a removed person's open session ends within the source's bound; a person added again gets the same principal; a name arrives; and, where the adapter manages people, an invite then a sign-in works and a removal ends the session. A new provider is an adapter, its fake and this suite.
