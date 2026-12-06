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
  date: 2026-12-06T08:49:52.706Z
  config: tla/services/auth/MembershipSources.cfg
  modelDigest: 429499e7e9a1a024e097c8c05fa28945915659552c6903c43d7639ecb6a22e5a
  states: 207
  held:
    - TypeOK
    - RosterFollowsAdmin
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
| Person | (issuer, subject). Never an email, never a provider-specific id. | the token's `iss` and `sub` |
| Tenancy | Does this token belong to this deployment? | either a claim that must equal the deployment's organization (`Tenancy::Claim`), or nothing, when the issuer and client are used by this deployment alone (`Tenancy::WholeIssuer`: a Cognito pool, a dedicated Okta app) |
| Role | admin or member. Anything unknown is member. | a claim that is one string or a list of strings; admin when any value equals the admin value |
| Profile | display name and verified email, both optional | `name` (then `preferred_username`), and `email` only when `email_verified` is true |
| Scopes | what clients ask the provider for | a setting per provider; `openid` always. `offline_access` is asked only of providers that need it for a refresh token |
| Standing | admin, member or removed, with the evidence of each change | the membership source below |

The verifier returns an `ExternalIdentity` with these facts and nothing vendor-specific. The registry writes the display name when it creates the person, and never over a name an admin set ([names](auth-person-names.md)).

## Who decides standing

Exactly one source owns a person's standing on a deployment (`MembershipSource`, which replaces `RoleOwner`):

| Source | When | Add or remove a person | How fast a removal lands |
|---|---|---|---|
| `Feed` | the provider publishes ordered membership events (WorkOS) | at the provider | feed poll + 1 s ([directory feed](auth-directory-feed.md)) |
| `Listing` | the provider can list current members (Cognito, any provider with a users API) | at the provider, or from Nessa when the adapter can manage people (`MemberManagement`: Cognito creates the user and AWS emails them) | list poll + 1 s |
| `Roster` | the provider only signs people in | in Nessa: an admin invites an email | at once: it is a registry write |
| `Token` | the provider's tokens name the organization and there is no directory | at the provider | one token lifetime |

`Token` is allowed only with `Tenancy::Claim`. With `Tenancy::WholeIssuer` and no directory the source must be `Roster`: otherwise anyone with an account at that issuer would be a member. Composition refuses to start with that combination.

### Roster: Nessa keeps the invite list

An admin invites an email with a role (and optionally a name). The invite waits in the registry. The first sign-in whose token carries that email, verified, uses the invite up: in one write the person gets their row, principal, membership and credential, with the invite's role and name. From then on the person is found by (issuer, subject), and their email no longer matters. Removing them is one registry write, and their open sockets close at the next one-second re-check. A removed person comes back only through a new invite, and then gets the same principal, groups and shares back. A token alone never makes or revives a member.

```mermaid
stateDiagram-v2
    [*] --> Unknown
    Unknown --> Invited: admin invites the email / invite stored with role and name
    Invited --> Unknown: admin withdraws the invite
    Invited --> Active: sign-in [verified email matches, invite unchanged] / bind (issuer, subject), invite used up
    Active --> Active: admin changes the role
    Active --> Removed: admin removes / sockets close at the next re-check
    Removed --> Reinvited: admin invites the email again
    Reinvited --> Active: sign-in [same subject or verified email matches] / same principal back
    Reinvited --> Removed: admin withdraws the invite
    Unknown --> Unknown: sign-in with no invite / refused
    Removed --> Removed: sign-in with no invite / refused
```

### Listing: the provider's member list

A provider that can only list its members has no event order to follow. The leader reads the whole list every poll and reduces it to a digest. When the digest equals the one stored, nothing is written. When it differs, the leader writes the whole list with the existing `resync` write: listed people get their role, every other hosted person is removed, and the stored cursor becomes `list:<digest>`. `ListingFeed` wraps any `MemberList` port as a `DirectoryFeed`, so the leader's follow loop, the catch-up rule and the registry writes are the ones the event feed already uses.

A list can return to an earlier content (removed, then added again), so "the stored cursor is the one I read" does not stop a paused old leader from writing a stale list. The registry's fence does. That is why the fence is required here and not only a second guard.

When the adapter can manage people, an admin's invite or removal in Nessa is a call to the provider followed by a nudge to the follow loop. The loop stays the only writer of standing: the action shows up in the next list.

## Model

`MembershipSources.tla` checks the two new sources against the registry guards, with one leader change and a paused old leader that can still write what it read.

| Rule | Meaning |
|---|---|
| `RosterFollowsAdmin` | a person is a member only with the role the admin last gave them; a waiting invite is the admin's last word; a person who was never invited is never a member |
| `ListingNeverRegresses` | the registry never goes back to a member list older than one it was already known to agree with |
| `NoDeposedWrite` | no write from a process below the store's fence lands |

Negative controls (`scripts/state-docs/probes/membership-sources.mjs`): a token alone making a member lets the uninvited person in; a binding that lands although the invite was withdrawn since it was read revives a removed person; a removal that leaves the invite waiting lets them straight back in; with no fence a paused leader's stale list overwrites a newer one.

The model leaves out token verification, the email comparison itself (unit tests), the event feed (its own model), and the delay between a managed action at the provider and the next list. It checks a bounded abstraction, not the code.

## Provider conformance

Every adapter runs one suite (`identity_provider_contract`, feature `contract-tests`) against a fake of its provider: a member signs in; an admin is an admin; an unknown role is a member; a token for another tenant is refused; a removed person's open session ends within the source's bound; a person added again gets the same principal; a name arrives; and, where the adapter manages people, an invite then a sign-in works and a removal ends the session. A new provider is an adapter, its fake and this suite.
