---
id: gateway-provider-sign-in
title: Pin each provider operation to one sign-in
kind: statechart
status: proposed
parent: gateway
summary: The GitHub issue provider's sign-in store owns a generation that every
  sign-in and sign-out bumps. A device-flow sign-in saves only if the generation
  it started under is still current, and every request of a provider operation,
  its token refresh included, goes ahead only under the generation the operation
  started with.
sources:
  - docs/state/tla/services/gateway/ProviderSignIn.tla
  - crates/nessa-github-provider/src/application/sign_in.rs
  - crates/nessa-github-provider/src/infrastructure/sign_in_store.rs
  - crates/nessa-github-provider/src/infrastructure/github.rs
  - crates/nessa-github-provider/src/application/provider.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderSignIn.tla
  config: tla/services/gateway/ProviderSignIn.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T10:19:37.425Z
  config: tla/services/gateway/ProviderSignIn.cfg
  modelDigest: 564c383a80063baaf5c6c3aed8a6443bf0b733851c2244cbb390889c4f067c44
  states: 666
  held:
    - WrittenAsInitiator
    - NoStaleSave
  broke: []
  unchecked: []
---
# Pin each provider operation to one sign-in

The built-in GitHub provider (`nessa issue-provider github`, #2283) keeps one
GitHub sign-in per data directory. Several processes can share it: the
provider the gateway runs, `sign-in` and `sign-out` from a terminal. A
provider operation takes several GitHub requests (read the issue, then post
the comment), and any request can find the token expired and refresh it.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| Who is signed in, and with which token | the sign-in store, under its file lock | loads it per request, never caches it |
| Which sign-in an operation acts for | the generation the operation read when it started | a request under any other generation is refused as `revoked` |
| Whether a device-flow result may be kept | the generation the sign-in read when it started | a sign-in or sign-out since then makes the result `cancelled` |

The generation is a counter kept in the data directory beside the lock, not
in the secret. A sign-out removes the secret but bumps the counter, so a
sign-in that started before a sign-in and sign-out pair can never match again.

## States

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> SignedIn: device-flow save under the generation it started with (generation + 1)
    SignedIn --> SignedIn: another device-flow save under the current generation (generation + 1)
    SignedIn --> SignedIn: token refreshed under the current generation (generation kept)
    SignedIn --> SignedOut: sign-out (generation + 1)
```

- **An operation** reads the generation once, when it starts. Each request
  loads the store and goes ahead only while the generation is the same, with
  the token stored under it. A comment is therefore posted as the account
  that was signed in when the write began, or not at all.
- **A refresh** after a 401 replaces the token only under the operation's
  generation. If another process refreshed first, the operation carries on
  with that token, which is the same sign-in. If the generation moved, the
  operation answers `revoked` and nothing is written.
- **A device-flow sign-in** reads the generation before it asks GitHub for a
  code. Its save is a compare-and-set on that generation; a sign-out or
  another sign-in that finished in the meantime makes it answer `cancelled`.

## Model coverage

The [model](../../tla/services/gateway/ProviderSignIn.tla) runs two device-flow
sign-ins at once for either of two accounts, sign-outs, and one operation of
two requests whose every answer can be a 401 that triggers a refresh. A ghost
counter of real authority changes judges each write against what was true
when its writer looked. It checks that every post is made as the account
that started the operation (`WrittenAsInitiator`) and that no sign-in or
refreshed token is saved over a change its writer did not see
(`NoStaleSave`). The controls save a device-flow result unconditionally,
reset the generation on sign-out, load a request's token without checking
the generation, and refresh without checking it; each breaks one of the two
rules.

The model takes a save and a sign-out as one step each. The code bumps the
generation first and then writes or deletes the secret, so a crash in between
leaves the previous sign-in under a new generation: operations already running
are refused, and nothing acts as an account that was not signed in.
