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
  - crates/nessa-gateway/src/product/socket/sign_in.rs
  - protocol/defaults/hosted-sign-in-return.json
  - protocol/fixtures/hosted-redirect-refusals.json
  - src-tauri/src/hosted_sign_in.rs
  - packages/nessa-client/src/application/hosted-sign-in.ts
  - crates/nessa-client-core/src/hosted.rs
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
    JitRead: "For an unknown person the leader reads that nothing is recorded."
    JitWrite: "The leader creates the membership from the token, only if still
      nothing is recorded for the person."
    Refresh: "The open socket takes a newer token; its deadline becomes that token's
      expiry."
    RecheckNow: "The socket's re-check for this second reads the registry and closes
      the socket when the membership is inactive."
    ExpireClose: "The socket's deadline passes and it closes as expired."
    ReadFeed: "The leader reads the next fact after the stored cursor."
    WriteFeed: "The leader writes the fact and the next cursor in one registry write,
      only if the stored cursor is still the one it read."
    FinishWrite: "(Unused here) the second half of a write that saved the cursor
      first; see the directory feed model."
    Tick: "One second passes, once this second's re-check ran and every owed expiry
      and feed read is done."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T07:47:45.058Z
  config: tla/services/auth/HostedSignIn.cfg
  modelDigest: 51883c49984a0692b38b9d659da0aa53630abd2c71575c77febfc737307728f2
  states: 1258
  held:
    - TypeOK
    - EventPathBound
    - TokenPathBound
    - RegistryFollowsFeed
    - Witness
  broke: []
  unchecked: []
---
# Sign in to a hosted org gateway

On a hosted org gateway the identity provider (IdP) decides whether a person is a member of the organization and whether they are an admin or a member (ADR-1705, contract 11). Nessa keeps its own principal, membership and credential for that person, and decides groups, shares and everything else. This page follows one person's socket from sign-in to close and says how quickly a removal or a sign-out at the provider reaches it.

## Who owns what

| Fact | Owner | Others |
|---|---|---|
| Whether the membership exists, and admin or member | the identity provider | the registry holds a copy. With a directory feed (WorkOS) only the feed changes it after the first sign-in. Without one (plain OIDC) the newest token does: a token whose `iat` is later than every one seen sets the role, and an older one handed in late changes nothing. A removal then shows only as no new token, so access ends when the last token expires. |
| Evidence of each change of standing | the registry store, committed with the change: before, after, cause (sign-in, token, directory fact with its cursor, resync), initiator (the person or the provider) and time; the newest 4096 are kept | P2-3 is to send them to the durable audit sink |
| Whether the person's provider session is live | the identity provider | Nessa sees it only as "no new token" |
| The person's Nessa principal, membership and credential | the registry store | the socket reads it every second |
| The external binding (issuer, subject) to that credential | the registry store, unique per (issuer, subject) | |
| The socket's deadline | the socket on the leader, from the last token it accepted | the client refreshes before it |
| Where a token may be sent | the client: only to the origin whose discovery named the issuer | |

## Sign-in, from the client's side

1. The client reads `GET /.well-known/nessa-identity` from the gateway it is adding. The answer names the issuer, the client id, the deployment's audience, the scopes and any authorize parameters the provider needs (for example the organization to sign in to). It names no vendor, no person and no secret, so any page may read it (`Access-Control-Allow-Origin: *`): the app's window and a window on another origin ask it before they can sign in.
2. The client reads the issuer's own OpenID configuration and runs the authorization code flow with PKCE. Where the provider sends the person back:
   - the desktop app: the documented loopback return address in `protocol/defaults/hosted-sign-in-return.json` (`src-tauri/src/hosted_sign_in.rs`, RFC 8252 §7.3), so providers that match redirect URIs byte-for-byte including the port accept it, from Devices › Add › Organization. When another process holds that port, the host refuses with `port-in-use`; before opening the browser, the host probes the provider's authorize endpoint with a disposable `state` and surfaces `redirect_refused` (`protocol/fixtures/hosted-redirect-refusals.json`) when the provider rejects the return address;
   - the desktop window in a browser: `hosted-return.html` on the window's own origin, which hands the address back on a `BroadcastChannel`. Every sign-in in the browser shares that channel, so each one takes only an address whose `state` is its own request's: a cancelled or parallel sign-in's answer never ends another;
   - the gateway's own web window: the window's address, `/?gateway`, which the gateway serves the window at with the provider's answer appended. The gateway serves its window only on loopback today (on this machine or over an SSH forward); serving it on a hosted gateway's public https origin is a later phase (P2-H), and this return needs no change there;
   - the CLI: the same documented loopback port from `protocol/defaults/hosted-sign-in-return.json` when free (falling back to an ephemeral loopback port if occupied), opened by `nessa login URL`. It keeps the tokens in a private file under the gateway's origin, and `nessa call --gateway URL` refreshes them on use, before it connects. A refresh holds that gateway's tokens from its read through the provider's answer to its write, so two processes never spend the same refresh token and a `nessa logout` or `nessa login` waits for the refresh rather than being undone by it ([holding a client's hosted tokens](auth-hosted-token-holder.md)). The desktop keeps a renewal only for the gateway entry that started it; a renewal that lands after that entry was removed or added again writes nothing. A desktop sign-in is one attempt, and a cancel stops it before it adds the gateway.
   - the phone: the system's ephemeral web sign-in sheet, which returns on the app's own redirect address. The phone runs the CLI's Rust sign-in (`NativeHostedGateway` in nessa-device-client), keeps the tokens in a Keychain item under the gateway's origin, and connects over the gateway's `/connection` WebSocket, which a loopback bridge (`nessa-client-core/src/hosted_link.rs`) turns into the same frames its paired-gateway session reads. `connection.refresh` is an ordinary request on that session.
3. It sends the token the discovery names (`presentedToken`) to `connection.authenticate` on the same origin, and to nothing else. That is the ID token for plain OIDC. WorkOS names the organization (`org_id`) only in its access token, whose `aud` is the client id, so a WorkOS gateway asks for the access token. A token is stored under the gateway's origin and is never sent to another host, whatever its `gatewayId`.
4. Before the token expires it signs in again silently (refresh token) and calls `connection.refresh` on the open socket. The socket's deadline becomes the new token's expiry; it never extends past a token the provider issued, and an older token handed in late never moves it earlier.

The gateway verifies the token: the issuer exactly, the signature from the issuer's published keys, `aud` naming the audience the presented token is issued for (an ID token: the gateway's client id; a WorkOS access token: the environment's client id or the requested resource, set by `NESSA_IDENTITY_TOKEN_AUDIENCE`, with `client_id` naming the gateway's application), the organization claim naming this deployment's organization (`Tenancy::Claim`; a deployment that has the issuer to itself reads no such claim, `Tenancy::WholeIssuer`, see [membership sources](auth-membership-sources.md)), and the token not expired. A token whose `aud` also names other audiences must name the client id as `azp`. A provider environment shared by two deployments of different organizations is kept apart by the organization claim; two deployments of the same organization in one environment (staging and production) must each register their own client id: a token for one is never accepted by the other.

Only asymmetric signatures count: `none` and every HMAC algorithm are refused whatever key is published, and so is a header naming a critical extension the verifier does not know. A token with no `kid` is accepted only from an issuer that publishes exactly one key. When a token names a `kid` the cached key set lacks, the keys are fetched again, but at most once per refresh interval, so a stream of unknown `kid`s cannot make the gateway hammer the provider. A key set read more than five minutes ago is read again before any key in it is trusted, even when the `kid` matches, so a key the provider withdrew stops working within five minutes. If that read fails, the token is refused rather than checked against the old keys. A token, key set, discovery document or directory answer that repeats a key in any object, such as two `role` claims, is refused whole, even when the copies agree: every provider answer is read through `adapters/provider_json.rs`, which keeps no copy, so no order of keys picks the role, organization, audience or expiry. The role claim is one string or a list of strings, and the person is an admin when any value is the admin value; a role the gateway does not recognise makes the person a member, never an admin. The verified identity also carries a profile: the first name claim that holds text (`name`, then `preferred_username`) and the `email`, which counts only under the [email rule](auth-membership-sources.md#nessas-model) or when the deployment declares its issuer's emails verified (`EmailTrust`). The CLI makes its provider calls with blocking HTTP, so they run on a blocking thread rather than on the runtime's own threads.

Then the registry decides, by the deployment's membership source (`MembershipSource`; this page describes `Feed` and `Token`, and [membership sources](auth-membership-sources.md) the member list and the roster): a known membership must be active, and the token's role is ignored (the directory feed owns the role after the first sign-in); an unknown person is created from the token, with the token's role, in a registry write that lands only while nothing is recorded for that person, so a removal the feed wrote in between wins (see [the directory feed](auth-directory-feed.md)). An unknown role becomes member, never admin. A membership the feed removed is never brought back by a token: only a feed fact that adds the person again does that.

Admin powers are not a property of the socket: every request is authorized by Cedar against the registry snapshot current at that request, so a role the feed changed applies to the next request after the write.

`connection.refresh` takes a token for the same person: it must verify to the same Nessa credential (same issuer and subject, same organization). The socket's deadline becomes that token's expiry and the session expiry the re-check reads moves with it. If verification succeeds but the gateway cannot return the complete renewed session, it closes the connection. The client signs in again.

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> Open: connection.authenticate [token verified, membership active or unknown] / deadline = token expiry
    SignedOut --> SignedOut: connection.authenticate [membership removed] / refuse unauthorized
    Open --> Open: connection.refresh [token verified, membership active] / deadline = new token expiry
    Open --> Closed: re-check each second [membership inactive] / close authorization_lost
    Open --> Closed: deadline passes / close credential_expired
    Open --> Closed: leader change / client reconnects with its token
    Closed --> Open: connection.authenticate on the new leader [token still valid]
```

## How fast access ends

There are two paths, and the shorter one wins.

- **Event path.** The provider removes the person, or makes an admin a member. The leader reads the directory feed at least once a second (see [directory feed](auth-directory-feed.md)) and writes the change to the registry. The socket re-checks once in every second, so it sees the write in the same second or the next. Bound: poll interval + feed read and write time + 1 s + one re-check read. A leader change adds the lease TTL and the new leader's catch-up read, because only the leader reads the feed and it admits nobody before it caught up.
- **Token path.** An admin signs the person out at the provider. There is no feed fact, so the socket closes when the last token's deadline passes: at most one token lifetime after the sign-out.

`verification/eval/enterprise/stories/hosted-revocation-delay.ts` measures both against the fake provider; the gateway records each delay through `nessa-telemetry`.

## Model

`HostedSignIn.tla` checks the design with one person, one socket, the leader and a clock in whole seconds. Two scenarios run: `feed` (one change at the provider, raced with a first sign-in) and `token` (a sign-out at the provider, with refreshes). Leader changes are the [directory feed](auth-directory-feed.md)'s model.

| Rule | Meaning |
|---|---|
| `EventPathBound` | a socket is never open more than poll interval + 1 s after a removal |
| `TokenPathBound` | a socket is never open past sign-out + token lifetime |
| `RegistryFollowsFeed` | after a fact is applied the registry holds exactly it until the next one |

The poll interval itself is an assumption of the model (the leader owes a feed read once a fact is that old); `verification/eval/enterprise/stories/hosted-revocation-delay.ts` measures it, with a burst of other people's sign-ins running, because no registry write names an org-wide revision and so sign-ins never refuse a feed write.

Negative controls (`scripts/state-docs/probes/hosted-sign-in.mjs`): a token that revives a removed membership, a sign-in that writes the token's role over the feed's, and a just-in-time create that lands although the feed wrote the person since it read each break `RegistryFollowsFeed`; a socket with no re-check breaks `EventPathBound` (in that scenario tokens live longer than the event bound); a refresh that adds a full lifetime instead of taking the new token's expiry breaks `TokenPathBound`; a witness shows a refreshed socket can outlive its first token.

The model leaves out token verification itself (issuer, signature, audience, organization), which unit tests in `crates/nessa-auth/src/adapters/oidc/` cover, the provider's refresh-token rotation, and a re-check slower than once a second. It checks a bounded abstraction, not the Rust or TypeScript code.
