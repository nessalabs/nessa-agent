---
id: auth-guest-settle
title: Stop a guest's turn on a personal chat
kind: statechart
status: proposed
summary: A turn a guest session starts rests on the statement that session
  holds. When a newer statement takes a team away, when the statement expires,
  when a share changes and when the owner unlinks the gateway, the turn stops in
  that same step.
parent: auth
sources:
  - docs/state/tla/services/auth/GuestSettle.tla
diagramLinks: {}
model:
  spec: tla/services/auth/GuestSettle.tla
  config: tla/services/auth/GuestSettle.cfg
  steps:
    Init: P is linked, nothing is shared, no statement is held, Kai is in the org
      and T.
    SetShareK: Someone in the owner shares with Kai, or stops; a turn it no longer
      lets drive stops.
    SetShareT: The same for team T.
    Unlink: The owner unlinks P; shares naming the org's people and teams go and
      every guest session closes, in one write.
    SetKaiActive: An org admin removes Kai from the org or adds Kai back.
    SetKaiInT: An org admin removes Kai from T or adds Kai back.
    SignKai: The org's gateway signs a session statement for Kai's key.
    Present: Kai's session hands P that statement; P keeps it if newer, and a turn
      it no longer lets drive stops.
    Tick: Time passes; an expired statement closes the session and the settle task,
      woken at that expiry, stops the turn.
    StartTurn: Kai's guest starts a turn.
    Check: A call of the turn asks again; refused, the turn stops.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:35:48.215Z
  config: tla/services/auth/GuestSettle.cfg
  modelDigest: f8ec333a3fa5bd917202e498ba13d465013c8d0ac184359d9ba284ca3cec1474
  states: 1108
  held:
    - TypeOK
    - ReachBounded
    - NoSessionPastExpiry
    - TurnRestsOnLiveReach
    - OrgSharesGoneWhenUnlinked
  broke: []
  unchecked: []
---
# Stop a guest's turn on a personal chat

A turn a [guest session](auth-guest-session.md) starts runs on P under the 8B rules ([share work](auth-resource-shares.md)): every call asks Cedar again. Track G adds three wakes to the settle task: a newer statement on the session (it may name fewer teams), the earliest expiry of a statement a shared turn rests on, and unlinking P, which removes the organization's shares and closes every guest session in one write under the share guard.

```mermaid
stateDiagram-v2
    [*] --> NoTurn
    NoTurn --> Running: a live statement and a use share let Kai drive
    Running --> NoTurn: a newer statement, its expiry, a share change or unlinking leaves nothing that lets Kai drive
    Running --> NoTurn: a call is refused
```

## Rules

- `ReachBounded`: every start and call is one the rule allows, with the one-life lag.
- `TurnRestsOnLiveReach`: a running turn is always one P would still let drive now.
- `NoSessionPastExpiry`: no session holds a statement past its life.
- `OrgSharesGoneWhenUnlinked`: an unlinked P holds no share naming the organization's people or teams, and no guest turn.

## Model coverage

Kai's key only (other holders' statements are in [guest session](auth-guest-session.md)); one share naming Kai (none or use) and one naming T. The API-key guard is [what it runs on](auth-shared-use-credential.md). Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/guest-session.mjs`:

- take a newer statement without settling
- let a turn outlive its statement's expiry
- keep the organization's shares when unlinking
- let a share change leave a turn running
