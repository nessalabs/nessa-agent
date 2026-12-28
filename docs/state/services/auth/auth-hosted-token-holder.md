---
id: auth-hosted-token-holder
title: "Hold a client's hosted tokens for one gateway"
kind: statechart
status: proposed
parent: auth
summary: "A client's tokens for a hosted gateway have one holder at a time. A
  CLI refresh holds them from its read through the provider's answer to its
  write, so two processes never spend the same single-use refresh token and a
  sign-out or a new sign-in waits for the refresh instead of being undone by it.
  A desktop sign-in is one attempt; every step it awaits checks the attempt is
  still current, so a cancel stops it before it adds the gateway. A code
  exchange holds its tokens only if no sign-out or newer sign-in replaced them
  while it waited."
sources:
  - docs/state/tla/services/auth/HostedTokenHolder.tla
  - docs/state/services/auth/auth-hosted-sign-in.md
  - crates/nessa-client-core/src/hosted.rs
  - crates/nessa-client-core/src/hosted/kept.rs
  - crates/nessa-gateway-host/src/cli/infrastructure/hosted.rs
  - crates/nessa-device-client/src/native_hosted.rs
  - src/desktop/devices/ui/add-organization.tsx
  - src/desktop/devices/model/join-organization.ts
  - packages/nessa-client/src/application/hosted-sign-in.ts
diagramLinks: {}
model:
  spec: tla/services/auth/HostedTokenHolder.tla
  config: tla/services/auth/HostedTokenHolder.cfg
  steps:
    Read: "A process takes the gateway's tokens (waiting while someone else holds
      them) and reads them."
    Exchange: "That process spends the refresh token at the provider. The provider
      accepts each refresh token once and answers with a new one; it refuses one
      it has already accepted."
    Busy: "The provider does not answer the refresh: it rate-limits it or is down.
      That says nothing about the refresh token, which it has not spent."
    Write: "That process writes the answer (or forgets the sign-in on a refusal) and
      lets go of the tokens."
    SignIn: "The person signs in again; the provider issues a new refresh token and
      it is stored. On the desktop this re-pairs the gateway: a new registry
      entry replaces the old one."
    Rebind: "A connection reconnects and now belongs to the current gateway entry."
    SignOut: "The person signs out; the stored tokens are forgotten."
    ExchangeStart: "A sign-in's code goes to the provider for tokens; the provider
      issues a refresh token for it."
    ExchangeHold: "The code exchange answers; its tokens are held only if no
      sign-out or newer sign-in replaced the tokens since it began."
    Begin: "The desktop starts a sign-in attempt; its code exchange goes out."
    Cancel: "The person cancels the current attempt."
    Exchanged: "An attempt's code exchange answers; the attempt adds the gateway
      only if it is still the current one."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T22:16:17.359Z
  config: tla/services/auth/HostedTokenHolder.cfg
  modelDigest: bbfc90d409de5d9663a711d37d01d3f905cfa325fe0c84e6e5afd09ab24d277d
  states: 1110
  held:
    - TypeOK
    - SignOutSticks
    - SignInKept
    - NoAddAfterCancel
    - Witness
  broke: []
  unchecked: []
---
# Hold a client's hosted tokens for one gateway

[Hosted sign-in](auth-hosted-sign-in.md) gives a client an identity token and a refresh token for one gateway. This page is about the client side: who may read and change those tokens while a refresh or a sign-in is waiting on the network.

## Who owns what

| Fact | Owner |
|---|---|
| The CLI's and the phone's tokens for a gateway | `SlotTokenStore` (`hosted/kept.rs`): what is kept and how its generation moves, decided once. Where it is kept is a `TokenSlots` place that only reads and writes bytes and gives one holder a turn: on the CLI one file per gateway origin with a lock file beside it (the turn holds across processes), on the phone one Keychain item per origin with the process's turn for that origin (`process_turn`: one per origin for the whole app, however many gateway objects were built over the Keychain). Whoever has the turn is the only reader-and-writer of that gateway's tokens. The kept bytes carry the tokens' generation, which a sign-in's code exchange checks before it writes. |
| A web window's tokens for a gateway | `HostedSignIn` in `@nessa/client/internal`, per place the tokens are kept (the store's `place`: a store that names none is the window's one place, and each `MemoryHostedTokenStore` is a place of its own): every read and write of a gateway's tokens in that place waits for the one before it, whichever connection it came through, so a refresh is held from its read through its write the same way, and `signOut()` waits for it. |
| Which refresh tokens still work | the identity provider. A refresh token is spent once; the provider answers with a new one. Only its `invalid_grant` answer says a refresh token no longer works, so only that answer forgets the sign-in. A rate limit (429), an outage (5xx), any other error or an answer without a token leaves the tokens as they were, and the refresh is tried again while the token lasts. |
| Whether a code exchange may hold its tokens | `HostedSignIn` in `@nessa/client/internal`: each gateway's tokens in a place have a generation that every sign-in and sign-out moves on. `complete()` reads it before the exchange goes out and holds the answer only if it has not moved, so an exchange that answers after a sign-out or a newer sign-in is refused (`superseded`) and writes nothing. |
| The desktop's sign-in attempt | `Attempts` in `add-organization.tsx`: the current attempt. The card's back chevron (the cancel), a newer attempt or leaving the card ends it. Which step the card shows, and that an answer for a step the person already left moves nothing, is `joinStep` in `src/desktop/devices/model/join-organization.ts` ([Join an organization card](../../../../design/features/desktop/join-organization-card.md)). |
| The desktop's saved tokens for a gateway | the gateway's registry entry, for the entry's whole life, not one connection's. Each connection reads the entry's saved credential every time it takes the tokens, and a refresh's answer is saved to the entry, whichever connection made it; both the read and the write go through the entry's one credential slot and happen only while the entry lives, so a connection of an entry the gateway was re-paired over finds no tokens and cannot spend the new entry's refresh token. A reconnect waits for the refresh the last connection has out (the `@nessa/client/internal` holder is per gateway in the window, not per connection) and then reads what it wrote. |

## The CLI and the phone: one holder per gateway

The phone runs the same Rust sign-in as the CLI (`NativeHostedGateway` in nessa-device-client), so everything below holds for it too: its turn is the app's one turn per origin (`process_turn`) instead of a lock file, and its tokens are a Keychain item instead of a file.

A CLI process that needs an identity token takes the gateway's tokens with `TokenStore::hold(origin)`. It keeps them while it reads them, while a refresh goes to the provider, and while it writes the answer. Another process that wants the same gateway's tokens waits. So:

- two `nessa call` runs that both find the token near its end refresh once: the second reads the tokens the first wrote and uses them;
- `nessa logout` while a refresh is out waits for it, then forgets the tokens, so the refresh cannot write them back;
- `nessa login` while a refresh is out waits for it, then writes the new sign-in over it.

The token file also keeps a generation that moves on with every sign-in and sign-out (`HeldTokens::renew`) and never with a refresh (`HeldTokens::replace`). `nessa login` reads it before it shows the provider's address and writes its tokens only if it has not moved, so a `nessa logout` or another `nessa login` that finished while it waited is not undone (`superseded`). A sign-out keeps the file with no tokens, so the generation outlives it.

The provider answering a refresh is bounded by the HTTP timeout (15 s), so a holder never waits longer than that. A sign-in waits for the person in the browser without holding the tokens; it takes them only to write.

A refresh forgets the tokens only when the provider answers `invalid_grant`, the OAuth answer for a refresh token it will not accept again. A busy provider (429 or 5xx), an unreachable one, another error or an answer without the gateway's token keeps them: the CLI reports the failure and the next run tries again; a window keeps refreshing on its retry timer while the token lasts.

An earlier design wrote with a compare (write only over what you read) and no holder across the exchange. It kept a sign-out from being undone, but two refreshes at once spent the same refresh token: the provider refused the second, that process forgot the sign-in, and the first process's good answer then found nothing to write over. The model's negative controls show both.

```mermaid
stateDiagram-v2
    [*] --> Free
    Free --> Held: hold(origin) / read the tokens
    Held --> Held: near expiry / spend the refresh token at the provider
    Held --> Free: answer / write the new tokens (refused: forget them)
    Free --> Free: sign in / sign out (each holds the tokens to write)
```

## The desktop: one attempt at a time

A desktop sign-in awaits several things in turn: a return address, the authorization address, the browser's answer, the code exchange and the registry. Each await goes through the current attempt, which answers only while the attempt is still current; otherwise it stops the attempt (and closes a return address it was given too late). A cancel, a newer attempt or leaving the page ends the attempt, so a code exchange that answers after a cancel never adds the gateway.

## Model

`HostedTokenHolder.tla` checks two CLI processes refreshing one gateway's tokens against a provider that accepts each refresh token once, with the person signing in and out at any point, a code exchange that answers late, and a desktop attempt that can be cancelled.

| Rule | Meaning |
|---|---|
| `SignOutSticks` | after a sign-out no refresh or late code exchange writes tokens back |
| `SignInKept` | while signed in and no refresh is out, the stored refresh token is one the provider still accepts, even after the provider was busy |
| `NoAddAfterCancel` | a cancelled attempt never adds its gateway |

Negative controls (`scripts/state-docs/probes/hosted-token-holder.mjs`): letting go of the tokens between the read and the write, even with a compare on the write, loses the sign-in (`SignInKept`); with neither a holder nor a compare a refresh undoes a sign-out (`SignOutSticks`); a refresh that forgets the sign-in when the provider is only busy loses it (`SignInKept`); a sign-out that does not take the tokens is undone by the refresh that holds them (`SignOutSticks`); a connection of a replaced gateway entry that still reads the tokens spends the new entry's refresh token and loses its sign-in (`SignInKept`); an attempt that does not check it is current after the exchange adds a cancelled gateway (`NoAddAfterCancel`); a code exchange that holds its answer without checking the generation writes tokens back after a sign-out (`SignOutSticks`). A bounded abstraction; it does not check the code.
