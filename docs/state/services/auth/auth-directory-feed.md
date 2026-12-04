---
id: auth-directory-feed
title: "Follow the identity provider's directory on the leader"
kind: statechart
status: proposed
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
---
# Follow the identity provider's directory on the leader

The identity provider (IdP) publishes membership changes as an ordered, replayable feed: a person added, their role changed, a person removed. On a hosted org gateway the leader (see [one leader per org deployment](../gateway/deployment-leader.md)) reads it and copies each fact into the registry, so the socket re-check of [hosted sign-in](auth-hosted-sign-in.md) sees a removal within a second of the write.

## Who owns what

| Fact | Owner |
|---|---|
| The facts and their order | the identity provider's feed (`DirectoryFeed` port; the WorkOS adapter reads its Events API) |
| How far Nessa has applied the feed (the cursor) | the registry store, in the same row set as the memberships it wrote |
| Which process reads the feed | the leader's `Scheduler`; followers never read it |

## One write per fact

A fact and the cursor after it land in **one** registry write that names the cursor it was read at (the store's expected revision) and carries the leader's epoch (the store's fence). Facts are idempotent: applying one twice leaves the same membership. So:

- a crash after the write repeats nothing harmful, and a crash before it loses nothing, because the cursor did not move;
- a paused old leader that wakes up and writes a fact it read before the leader change is refused, by the fence and by the moved cursor, so the registry never goes back to an older position.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Read: poll each second [leader] / read facts after the stored cursor
    Read --> Idle: write fact + next cursor [epoch >= fence, cursor unchanged] / applied
    Read --> Idle: write refused [deposed or cursor moved] / drop, read again
    Idle --> Idle: leader change / new leader raises the fence, reads from the stored cursor
```

A fact for a person who never signed in is still written: a removal leaves a removed membership, so a later sign-in with an older token is refused rather than creating the person. Roles: `admin` from the provider becomes the Nessa admin role, anything else becomes member. Groups stay Nessa's.

## Model

The [hosted sign-in](auth-hosted-sign-in.md) model's `failover` scenario checks this page: two processes, a leader change at any point, the old leader still able to finish a read it started, and a remove, add, remove sequence at the provider.

Negative controls (`scripts/state-docs/probes/hosted-sign-in.mjs`): saving the cursor before the fact, with a leader change between, loses the fact and breaks `RegistryFollowsFeed`; a registry write with neither the fence nor the cursor check lets a paused leader move the registry back and breaks `CursorNeverRegresses`; a witness shows the same token signing in again on the new leader. In this model either guard alone is enough to stop the paused leader (the cursor check catches a write after the new leader applied anything, the fence catches the rest); the code keeps both, as contracts 3 and 4 of ADR-1705 require. A bounded abstraction; it does not check the code.
