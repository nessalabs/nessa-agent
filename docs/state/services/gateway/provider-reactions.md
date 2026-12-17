---
id: gateway-provider-reactions
title: Set a reaction on a provider issue
kind: statechart
status: proposed
parent: gateway
summary: A reaction is the person's wanted state, sent once per toggle and one
  write at a time per issue or comment. After a lost reply or a restart the
  gateway reads the issue before sending more, and a late effect of a lost
  request changes the issue version, so the gateway reads again.
sources:
  - docs/state/tla/services/gateway/ProviderReactions.tla
  - crates/nessa-gateway/src/providers/writes.rs
  - crates/nessa-issues/src/infrastructure/provider_writes.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderReactions.tla
  config: tla/services/gateway/ProviderReactions.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T08:29:10.814Z
  config: tla/services/gateway/ProviderReactions.cfg
  modelDigest: 1b054b25b08f6bd1ded946d0ac430cca908f28a15dd50fb1629cd286191c511f
  states: 305
  held:
    - OneWriteAtATime
    - NoAutoResend
    - KnownIsTrue
  broke: []
  unchecked: []
---
# Set a reaction on a provider issue

A reaction is a wanted state, on or off, for one issue or one comment, as the
signed-in person. Every issue and comment the provider returns carries its
reactions with the count and whether they are the person's own (`mine`), so
the gateway reads the true state rather than guessing it.

```mermaid
stateDiagram-v2
    [*] --> Known
    Known --> Sending: toggle (one write per target at a time)
    Sending --> Known: reply, shown state = sent state
    Sending --> Unknown: reply lost or restart
    Unknown --> Known: read the issue again
    Known --> Unknown: a late effect of a lost request changed the issue version
```

| Fact | Owner |
| --- | --- |
| The wanted state | the person's last toggle, in the gateway |
| The upstream state | the provider; read from the issue's `reactions` |
| Whether the gateway's copy is current | the issue version: any reaction change gives the issue a new version |

Each toggle is sent once. The gateway never resends a reaction by itself: a
request whose reply was lost may still take effect later, and that effect
changes the issue's version, so the next sync tells the gateway to read again.
The person always sees what the provider last said.

## Model coverage

The [model](../../tla/services/gateway/ProviderReactions.tla) keeps a lost
request's upstream effect alive across timeouts and restarts and lets it land
at any later point. It checks that one write per target is in flight, that the
gateway sends at most one write per toggle (`NoAutoResend`), and that whenever
it thinks its copy is current and nothing is in flight or still landing from a
lost request, the copy is right (`KnownIsTrue`).

## As built

Reactions go through the same writer and receipt journal as comments
([provider-writes](provider-writes.md#as-built)). The partial unique index
`one_reaction_in_flight` keeps one `sent` reaction per issue or comment
target, so a second toggle while one is in flight answers busy. An unknown
receipt frees the target; the caller reads the issue again before showing
the state, which is the model's read after a lost reply. A changed item
answers `conflict` from `provider_visible`, before any receipt.
