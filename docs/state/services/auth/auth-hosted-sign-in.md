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
    Change: "The provider changes the membership (removed, member or admin) and
      appends a fact to its directory feed."
    Revoke: "An admin signs the person out at the provider. No feed fact follows."
    Issue: "The provider issues an org-scoped identity token, with the role, to a
      member whose provider session is live."
    SignIn: "The leader verifies a token and admits the socket for a known active
      membership."
    JitRead: "For an unknown person the leader reads the registry and its revision."
    JitWrite: "The leader creates the membership from the token, naming the revision
      it read; refused when another write landed between."
    Refresh: "The open socket takes a newer token; its deadline becomes that token's
      expiry."
    RecheckNow: "The socket's re-check for this second reads the registry and closes
      the socket when the membership is inactive."
    ExpireClose: "The socket's deadline passes and it closes as expired."
    ReadFeed: "The leader reads the next fact and the registry revision."
    WriteFeed: "The leader writes the fact and the next cursor in one registry write
      that names the revision it read."
    FinishWrite: "(Unused here) the second half of a write that saved the cursor
      first; see the directory feed model."
    Tick: "One second passes, once this second's re-check ran and every owed expiry
      and feed read is done."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T07:39:26.347Z
  config: tla/services/auth/HostedSignIn.cfg
  modelDigest: 341eb1244523edd6e6db3e24234531c529b720ab77f86b8065c5001d1d05e6af
  states: 1516
  held:
    - TypeOK
    - EventPathBound
    - AdminPathBound
    - TokenPathBound
    - DeadlineFromToken
    - RegistryFollowsFeed
    - CursorNeverRegresses
    - Witness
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

The gateway verifies the token: the issuer exactly, the signature from the issuer's published keys, `aud` naming the gateway's client id, the organization claim naming this deployment's organization, and the token not expired. A token whose `aud` also names other audiences must name the client id as `azp`. A provider environment shared by two deployments of different organizations is kept apart by the organization claim; two deployments of the same organization in one environment (staging and production) should each register their own client id.

Then the registry decides: a known membership must be active, and the token's role is ignored (the directory feed owns the role after the first sign-in); an unknown person is created from the token, with the token's role, in a registry write that names the revision it read, so a removal the feed wrote in between wins (see [the directory feed](auth-directory-feed.md)). An unknown role becomes member, never admin. A membership the feed removed is never brought back by a token: only a feed fact that adds the person again does that.

`session.refresh` takes a token for the same person: it must verify to the same Nessa credential (same issuer and subject, same organization). The socket's deadline becomes that token's expiry and the session expiry the re-check reads moves with it.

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

- **Event path.** The provider removes the person, or makes an admin a member. The leader reads the directory feed at least once a second (see [directory feed](auth-directory-feed.md)) and writes the change to the registry. The socket re-checks once in every second, so it sees the write in the same second or the next. Bound: poll interval + feed read and write time + 1 s + one re-check read. A leader change adds the lease TTL and the new leader's catch-up read, because only the leader reads the feed and it admits nobody before it caught up.
- **Token path.** An admin signs the person out at the provider. There is no feed fact, so the socket closes when the last token's deadline passes: at most one token lifetime after the sign-out.

`revocationDelay.mjs` measures both against the fake provider and prints them; the gateway records each delay through `nessa-telemetry`.

## Model

`HostedSignIn.tla` checks the design with one person, one socket, the leader and a clock in whole seconds. Two scenarios run: `feed` (one change at the provider, raced with a first sign-in) and `token` (a sign-out at the provider, with refreshes). Leader changes are the [directory feed](auth-directory-feed.md)'s model.

| Rule | Meaning |
|---|---|
| `EventPathBound` | a socket is never open more than poll interval + 1 s after a removal |
| `AdminPathBound` | the registry the socket reads says admin no longer than that after the provider stopped |
| `TokenPathBound` | a socket is never open past sign-out + token lifetime |
| `DeadlineFromToken` | the socket's deadline is the expiry of the token it accepted last |
| `RegistryFollowsFeed` | after a fact is applied the registry holds exactly it until the next one |
| `CursorNeverRegresses` | the registry never goes back to an older feed position |

Negative controls (`scripts/state-docs/probes/hosted-sign-in.mjs`): a token that revives a removed membership, a sign-in that writes the token's role over the feed's, and a just-in-time create that does not name the revision it read each break `RegistryFollowsFeed`; a socket with no re-check breaks `EventPathBound` (the token lifetime in the config is longer than the event bound); a refresh that adds a full lifetime instead of taking the new token's expiry breaks `DeadlineFromToken`; a witness shows a refreshed socket can outlive its first token.

The model leaves out token verification itself (issuer, signature, audience, organization), which unit tests in `crates/nessa-auth/src/adapters/oidc/` cover, the provider's refresh-token rotation, and a re-check slower than once a second. It checks a bounded abstraction, not the Rust or TypeScript code.
