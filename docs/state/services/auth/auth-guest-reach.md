---
id: auth-guest-reach
title: Reach a teammate's personal chat as a guest
kind: statechart
status: proposed
summary: A teammate reaches a chat shared from someone's own gateway through a
  guest key their own gateway holds. The org's gateway signs who the key's
  holder is once, at enrollment, and which teams they are in for at most five
  minutes at a time. The personal gateway keeps the link and nothing else, and
  asks Cedar with the linked person and the live statement's teams.
parent: auth
sources:
  - docs/state/tla/services/auth/GuestReach.tla
  - docs/state/tla/services/auth/GuestEnroll.tla
diagramLinks: {}
model:
  spec: tla/services/auth/GuestReach.tla
  config: tla/services/auth/GuestReach.cfg
  steps:
    Init: Nothing is shared, no team statement is held, and Kai is in team T.
    SetShareK: Someone in the owner shares the chat with Kai, or changes or removes
      it. Use records the owner's consent to pay, and a write stops a turn it no
      longer lets drive.
    SetShareT: The same for team T.
    Withdraw: The owner withdraws consent to pay; a running turn stops.
    SetKaiInT: An org admin removes Kai from T or adds Kai back. Nothing reaches P.
    Attest: The org signs a fresh team statement for the key's holder and the
      guest's session hands it to P.
    Tick: Time passes; a statement that reaches its life is dropped.
    StartTurn: Kai's guest starts a turn.
    Check: A call of that turn asks again; refused, the turn stops.
    Read: A guest reads; P asks first.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:22:24.028Z
  config: tla/services/auth/GuestReach.cfg
  modelDigest: 51aa64be867b4de8e67ad327e8db4c91757032b64ccf510ddf474332547fb822
  states: 1173
  held:
    - TypeOK
    - ReachBounded
    - EveReachesNothing
    - NoTeamReachAfterExpiry
    - DriveOnlyPaid
  broke: []
  unchecked: []
---
# Reach a teammate's personal chat as a guest

Someone shares a chat that runs on their own gateway P (their laptop or Cloud Box) with a teammate, or with a team, of their organization. The teammate signs in to the organization's gateway O, never to P. Their own gateway holds a guest key that P admits, and their window reaches P through it. The chat never moves. This is enterprise piece 2, track G, built on [share work](auth-resource-shares.md).

Authorities, each read where it is used and never copied:

- O's registry: who a guest key's holder is, asked when O signs, and which teams they are in now;
- P's registry: the org link (O's key, written by P's owner), each guest credential `guest:<key>` and its link to the person O signed for, written once at enrollment;
- P's grant store: the shares and the owner's consent to pay for use ([share work](auth-resource-shares.md));
- the launch record: whether the chat's agent runs on an API key ([what it runs on](auth-shared-use-credential.md));
- O's team statement, held on P per guest key until it expires. P keeps nothing past that.

```mermaid
stateDiagram-v2
    [*] --> NotLinked
    NotLinked --> Linked: owner links P with O's registration
    Linked --> NotLinked: owner unlinks, every guest goes
    state Linked {
        [*] --> NoGuest
        NoGuest --> Guest: enroll with O's statement, a share might reach them
        Guest --> NoGuest: owner removes the guest
        state Guest {
            [*] --> PersonOnly
            PersonOnly --> WithTeams: a live team statement arrives
            WithTeams --> WithTeams: a newer statement replaces it
            WithTeams --> PersonOnly: the statement expires
        }
    }
```

A guest reaches the chat as its linked person and, while a team statement is live, as the teams that statement names. Guest membership of P's organization grants nothing on its own: Cedar's `guest.share_only` forbids every guest ask that no share row admits.

## Rules

- `ReachBounded`: a guest reads or drives only as the rule allows: through a share naming its linked person, or through a team share while its person is in that team, or left it less than one statement's life ago.
- `EveReachesNothing`: a guest key whose person nothing is shared with reads nothing, whatever statement O signed for it.
- `NoTeamReachAfterExpiry`: P never holds a team statement past its life.
- `DriveOnlyPaid`: a guest's running turn has the owner's consent to pay (the API-key guard is [what it runs on](auth-shared-use-credential.md)).

How a key becomes a guest, and what the relay serves, is [enroll a guest](auth-guest-enroll.md).

## Model coverage

The model follows one personal gateway, one chat, two enrolled guest keys (Kai's and Eve's), one share naming Kai and one naming team T, with a statement life of two ticks. Enrollment and the org link are in [enroll a guest](auth-guest-enroll.md); share end times and the share guard are in [share work](auth-resource-shares.md); the agent is taken to run on an API key ([what it runs on](auth-shared-use-credential.md)). Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/guest-reach.mjs` removes one guard at a time, and each must break a rule:

- accept an expired statement
- accept a statement O signed for another key's holder
- let guest membership read without a share
- keep a statement past its life
- drive without the owner's consent to pay
