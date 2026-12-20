---
id: auth-directory-feed
title: "Follow the identity provider's directory on the leader"
kind: statechart
status: reference
parent: auth
summary: "Only the leader reads the identity provider's directory feed. It
  writes each membership fact and the feed cursor in one fenced registry write,
  so a leader change never loses a fact and a paused old leader can never move
  the registry back to an older position."
sources:
  - docs/state/tla/services/auth/HostedSignIn.tla
  - docs/state/services/gateway/deployment-leader.md
  - crates/nessa-auth/src/application/directory_feed.rs
diagramLinks: {}
model:
  spec: tla/services/auth/DirectoryFeed.tla
  config: tla/services/auth/DirectoryFeed.cfg
  steps:
    Change: "The provider changes the membership (removed, then admin again) and
      appends a fact to its feed."
    Issue: "The provider issues an identity token with the person's role."
    SignIn: "The leader admits a sign-in for a known active membership."
    JitRead: "The leader reads that nothing is recorded for the person."
    JitWrite: "That process creates the membership with its epoch; refused below
      the fence or when something was recorded since."
    ReadFeed: "A process that believes it leads reads the fact after the stored cursor."
    WriteFeed: "That process writes the fact and the next cursor in one registry
      write, refused below the fence or when the stored cursor moved."
    FinishWrite: "(Control only) the second half of a write that saved the cursor first."
    Stop: "The leader stops; it may still hold reads it will try to write."
    Takeover: "After the lease TTL another process takes the lease at the next epoch
      and raises the registry's fence."
    CatchUp: "The new leader has read the feed to its head and starts admitting."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T07:47:50.376Z
  config: tla/services/auth/DirectoryFeed.cfg
  modelDigest: 76ec4f242a8e8ef8078694bed1dba9df3541885cfd0814d7f6d3f8758ac0efb2
  states: 461
  held:
    - TypeOK
    - RegistryFollowsFeed
    - CursorNeverRegresses
    - NoAdmitAfterKnownRemoval
    - NoDeposedWrite
    - Witness
  broke: []
  unchecked: []
---
# Follow the identity provider's directory on the leader

The identity provider (IdP) publishes membership changes as an ordered, replayable feed: a person added, their role changed, a person removed. On a hosted org gateway the leader (see [one leader per org deployment](../gateway/deployment-leader.md)) reads it and copies each fact into the registry, so the socket re-check of [hosted sign-in](auth-hosted-sign-in.md) sees a removal within a second of the write.

## Who owns what

| Fact | Owner |
|---|---|
| The facts and their order | the identity provider's feed (`DirectoryFeed` port; the WorkOS adapter reads its Events API) |
| How far Nessa has applied the feed (the cursor) | the registry store, in the same row set as the memberships it wrote |
| Which process reads the feed | the leader's `Scheduler`; followers never read it |

## Two writers, one guard

The registry has two writers for a hosted person: the feed (a fact and its cursor) and a first sign-in (the just-in-time create of an unknown person). Both writers key a person the same way: (issuer, provider user id). The provider user id is the token's `sub` and the user id in every feed fact; the adapter checks the two are the same id space (for WorkOS, `sub` and the membership's `user_id` are both the `user_…` id), and a row the feed writes for a person who never signed in stores that key, so a later sign-in finds it. Each write carries the writer's epoch and lands only if what it read still holds: the feed write only while the stored cursor is the one it read from, the create only while nothing is recorded for that person. The store refuses a write below its own fence (`Deposed`) or when what it read changed (`Stale`); the writer reads again. Neither write names an org-wide registry revision, so a burst of other people's sign-ins never refuses a feed write and cannot stretch the event bound. Facts are idempotent: applying one twice leaves the same membership. So:

- a crash after a write repeats nothing harmful, and a crash before it loses nothing, because the cursor did not move;
- a paused old leader that wakes up and writes something it read before the leader change is refused, so the registry never goes back to an older position;
- a sign-in that read "unknown" just before the feed wrote a removal is refused, because the removal is now recorded, so a removal is never overwritten by a token.

A token creates a membership only when nothing is recorded for that person, with the token's role. After that only the feed changes the membership or its role (`MembershipSource::Feed`; a provider with no feed is `MembershipSource::Token`, and [membership sources](auth-membership-sources.md) lists the other two, a member list and a roster Nessa keeps). Every change of a person's standing goes through one store function that writes the row, the Nessa membership and the change's evidence together; a fact that restates the current standing records nothing, and a resync records one change per person whose standing it actually changes. A fact for a person who never signed in is still written: a removal leaves a removed membership, so a later sign-in with an older token is refused. A person the provider adds again gets the same principal and membership back, with their groups and shares, when the feed's fact arrives; until then their sign-in is refused. `admin` from the provider becomes the Nessa admin role, anything else member. Groups stay Nessa's.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Read: poll each second [leader, caught up] / read facts after the stored cursor
    Read --> Idle: write fact + next cursor [epoch >= fence, cursor unchanged] / applied
    Read --> Idle: write refused [deposed or cursor moved] / drop, read again
    Idle --> CatchingUp: lease taken at a new epoch / raise the fence
    CatchingUp --> Idle: feed read to its head / start admitting sign-ins
```

## Leader changes

Only the leader reads the feed, so a leader change leaves the feed unread for the lease TTL. The new leader raises the registry's fence with a write of its own (`ExternalMembers::claim`, so the fence rises even when the feed has nothing new), then reads the feed to its head before it admits any sign-in, so it never creates a person from a token while a removal is waiting in the feed. A paused old leader may still run its socket loop for a moment when it wakes, before it learns its term ended; what keeps that safe is that its re-check reads the current registry, which the new leader keeps on the feed, and that every registry write it attempts is fenced. Its term ends at its next lease renewal and it closes its sockets then; a follower that relays sockets to the leader closes them when the leader changes, and clients sign in again with the token they hold. The event-path bound during a leader change is therefore the lease TTL plus the catch-up read.

## When the cursor is lost

Every ordinary change (a person added, a role changed, a person removed) is one fact applied to one person; nothing is re-read. This section is only for the rare case where the provider no longer has the events after the stored cursor, for example after nobody led the deployment for longer than the provider keeps events. Even then nothing is rebuilt: the member list is compared with the registry, people still listed keep their principal, groups and shares, and only roles and removals change.

A provider keeps its events for a limited time. When the stored cursor is no longer valid the adapter answers `CursorExpired`; the leader then stops admitting sign-ins, lists the organization's members, and writes one registry write that sets every listed person's role (and keeps a listed name for the principal a first sign-in makes), marks every hosted person not in the list removed, and stores the provider's newest cursor. The write lands only while the stored cursor is still the expired one, like any feed write. Until it lands, open sockets keep reading the registry as it was, so for this path the bound is the time to notice the expired cursor (one poll) plus the snapshot read and write plus one re-check. A snapshot lists only current members, so it cannot record a removal for a person who never signed in; a just-in-time create therefore does not admit a token whose `iat` is earlier than the resync time plus the 60 s clock skew (the resync time is the gateway's clock, `iat` the provider's). It answers temporarily unavailable rather than refused: within a poll the feed either lists the person (and the existing row admits them) or a fresh token is admitted, so the client tries again.

## Model

`DirectoryFeed.tla` checks the registry's two writers with two processes, one leader change at any point, a paused old leader that can still write what it read, and the provider playing "removed, then admin again". It has no clock; the socket's bounds are [hosted sign-in](auth-hosted-sign-in.md)'s model.

| Rule | Meaning |
|---|---|
| `RegistryFollowsFeed` | after a fact is applied the registry holds exactly it until the next one |
| `CursorNeverRegresses` | the registry never goes back to an older feed position |
| `NoAdmitAfterKnownRemoval` | a new leader neither admits nor creates a person the provider had already removed when it took the lease |
| `NoDeposedWrite` | guard check: no write from a process below the store's fence lands |

Negative controls (`scripts/state-docs/probes/hosted-sign-in.mjs`): saving the cursor before the fact, with a leader change between, loses the fact (`RegistryFollowsFeed`); a write with neither fence nor a check of what it read lets a paused leader move the registry back (`CursorNeverRegresses`); a new leader that admits before catching up lets in a person the provider had removed (`NoAdmitAfterKnownRemoval`); with no fence a paused leader's write lands (`NoDeposedWrite`). That last one is a guard check, not a found bug: the conditional writes alone keep the registry on the feed in this model, and the fence is there because contract 3 requires it of every shared store; a witness shows the new leader admitting the same token. The lost-cursor resync is specified here and tested in code, not modelled. A bounded abstraction; it does not check the code.
