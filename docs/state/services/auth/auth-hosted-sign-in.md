---
id: auth-hosted-sign-in
title: "Sign in to a hosted org gateway"
kind: statechart
status: proposed
parent: auth
summary: "On a hosted org gateway the identity provider decides who is a member
  and whether they are an admin. A client signs in with plain OpenID Connect,
  sends the identity token only to the gateway it was issued for, and keeps the
  socket open by refreshing before the token expires. A removal reaches the
  socket within the feed poll plus one second; a sign-out at the provider within
  one token lifetime."
sources:
  - docs/state/tla/services/auth/HostedSignIn.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-auth/src/application/session.rs
  - crates/nessa-gateway/src/product/socket.rs
diagramLinks: {}
model:
  spec: tla/services/auth/HostedSignIn.tla
  config: tla/services/auth/HostedSignIn.cfg
  steps:
    Remove: "The provider removes the person from the organization and appends a
      fact to its directory feed."
    Add: "The provider adds the person back and appends a fact."
    Revoke: "An admin signs the person out at the provider. No feed fact follows."
    Issue: "The provider issues an org-scoped identity token to a member whose
      provider session is live."
    SignIn: "The leader verifies a token and admits the socket; an unknown
      membership is created from the token."
    Refresh: "The open socket takes a newer token; its deadline becomes that token's
      expiry."
    RecheckClose: "The once-a-second re-check finds the membership inactive and
      closes the socket."
    ExpireClose: "The socket's deadline passes and it closes as expired."
    ReadFeed: "The leader reads the next fact after the stored cursor."
    WriteFeed: "The leader writes the fact and the next cursor in one fenced
      registry write."
    FinishWrite: "(Control only) the second half of a write that saved the cursor first."
    Failover: "The leader stops; another process takes the lease at the next epoch
      and raises the registry's fence. The old one may still hold a fact it
      read."
    Tick: "One second passes, once every owed re-check, expiry and feed read is
      done."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T07:28:02.085Z
  config: tla/services/auth/HostedSignIn.cfg
  modelDigest: 65c78a84d3e472b7dc7ec94e99a37ada6f37d1a09b46acb857d61276d5b70969
  states: 1671
  held:
    - TypeOK
    - EventPathBound
    - TokenPathBound
    - DeadlineFromToken
    - RegistryFollowsFeed
    - Witness
    - CursorNeverRegresses
  broke: []
  unchecked: []
---
# Sign in to a hosted org gateway

On a hosted org gateway the identity provider (IdP) decides whether a person is a member of the organization and whether they are an admin or a member (ADR-1705, contract 11). Nessa keeps its own principal, membership and credential for that person, and decides groups, shares and everything else. This page follows one person's socket from sign-in to close and says how quickly a removal or a sign-out at the provider reaches it.

## Who owns what

| Fact | Owner | Others |
|---|---|---|
| Whether the membership exists, and admin or member | the identity provider | the registry holds a copy, written only from a token (first sign-in) or from the directory feed |
| Whether the person's provider session is live | the identity provider | Nessa sees it only as "no new token" |
| The person's Nessa principal, membership and credential | the registry store | the socket reads it every second |
| The external binding (issuer, subject) to that credential | the registry store, unique per (issuer, subject) | |
| The socket's deadline | the socket on the leader, from the last token it accepted | the client refreshes before it |
| Where a token may be sent | the client: only to the origin whose discovery named the issuer | |

## Sign-in, from the client's side

1. The client reads `GET /.well-known/nessa-identity` from the gateway it is adding. The answer names the issuer, the client id, the deployment's audience, the scopes and any authorize parameters the provider needs (for example the organization to sign in to). It names no vendor.
2. The client reads the issuer's own OpenID configuration and runs the authorization code flow with PKCE: a loopback redirect on the desktop and the CLI, the gateway's `/auth/callback` on the web.
3. It sends the ID token to `session.authenticate` on the same origin, and to nothing else. A token is stored under the gateway's origin and is never sent to another host, whatever its `gatewayId`.
4. Before the token expires it signs in again silently (refresh token) and calls `session.refresh` on the open socket. The socket's deadline becomes the new token's expiry; it never extends past a token the provider issued.

The gateway verifies the token (issuer exactly, signature from the issuer's keys, `aud` names the client id, the organization claim names this deployment's organization, not expired). Then the registry decides: a known membership must be active; an unknown one is created from the token, with the token's role (an unknown role becomes member, never admin). A membership the directory feed removed is never brought back by a token: only a feed fact that adds the person again does that, so an old token cannot undo a removal.

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> Open: session.authenticate [token verified, membership active or unknown] / deadline = token expiry
    SignedOut --> SignedOut: session.authenticate [membership removed] / refuse unauthorized
    Open --> Open: session.refresh [token verified, membership active] / deadline = new token expiry
    Open --> Closed: re-check each second [membership inactive] / close authorization_lost
    Open --> Closed: deadline passes / close credential_expired
    Open --> Closed: leader change / client reconnects with its token
    Closed --> Open: session.authenticate on the new leader [token still valid]
```

## How fast access ends

There are two paths, and the shorter one wins.

- **Event path.** The provider removes the person. The leader reads the directory feed at least once a second (the feed's own page, [directory feed](auth-directory-feed.md)), writes the removal to the registry, and the socket's once-a-second re-check closes it. Bound: poll interval plus one second. A leader change adds the lease TTL, because only the leader reads the feed.
- **Token path.** An admin signs the person out at the provider. There is no feed fact, so the socket closes when the last token's deadline passes: at most one token lifetime after the sign-out.

`revocationDelay.mjs` measures both against the fake provider and prints them; the gateway records each delay through `nessa-telemetry`.

## Model

`HostedSignIn.tla` checks the design with one person, one socket and a clock in whole seconds. Three scenarios run, each with its own bounds so the three stay under the checker's cap: `feed` (one removal, a slow clock), `token` (a sign-out at the provider, with refreshes) and `failover` (a leader change during remove, add, remove, with a paused old leader; explained on the [directory feed](auth-directory-feed.md) page).

| Rule | Meaning |
|---|---|
| `EventPathBound` | a socket is never open more than poll interval + 1 s after a removal |
| `TokenPathBound` | a socket is never open past sign-out + token lifetime |
| `DeadlineFromToken` | the socket's deadline never exceeds every token the provider issued |
| `RegistryFollowsFeed` | after the registry applied a removal, nothing but an add makes the membership active again |
| `CursorNeverRegresses` | the registry never goes back to an older feed position |

Negative controls (`scripts/state-docs/probes/hosted-sign-in.mjs`): a token that re-activates a removed membership breaks `RegistryFollowsFeed`; a socket with no re-check breaks `EventPathBound` (the token lifetime in the config is longer than the event bound); a refresh that adds a full lifetime instead of taking the new token's expiry breaks `DeadlineFromToken`; a witness shows a refreshed socket can outlive its first token. The failover controls are listed on the [directory feed](auth-directory-feed.md) page.

The model leaves out token verification itself (issuer, signature, audience, organization), which unit tests in `nessa-auth/src/adapters/oidc/` cover, and the provider's own refresh-token rotation. It checks a bounded abstraction, not the Rust or TypeScript code.
