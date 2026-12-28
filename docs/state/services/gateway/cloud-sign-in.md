---
id: gateway-cloud-sign-in
title: Sign in to Nessa Cloud, and out of it
kind: statechart
status: implemented
parent: gateway
summary: Every sign-in that lives at Nessa Cloud is in use, on the list of those
  to end, or in the hands of the attempt that asked for it. News about one
  sign-in never ends another.
sources:
  - crates/nessa-gateway-cloud/src/nessa_cloud/application/connections.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/domain/sign_ins.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/infrastructure/vault_store.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudSignIn.tla
  config: tla/services/gateway/CloudSignIn.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T14:14:58.604Z
  config: tla/services/gateway/CloudSignIn.cfg
  modelDigest: 52bcf9d5bbed4683d76d7835a374423c9f48cebed8f866753f05404606001846
  states: 637
  held:
    - TypeOK
    - NoneIsForgotten
    - EndedIsNotUsed
    - UsedIsAlive
    - NothingWrong
  broke: []
  unchecked: []
---
# Sign in to Nessa Cloud, and out of it

A sign-in is made by Nessa Cloud and lives there until somebody ends it. This
page follows it from the browser to its end, so that none is left behind on the
person's list of devices.

## The attempt

```mermaid
stateDiagram-v2
    [*] --> Waiting: a person chose to sign in
    Waiting --> [*]: cancelled, denied, too late or a wrong answer
    Waiting --> Finishing: the browser brought the locked answer
    Finishing --> [*]: refused
    Finishing --> InUse: written down in the place of the same person's earlier one
    Finishing --> Deciding: written down on the list of those to end
    Deciding --> InUse: still wanted, and recorded
    Deciding --> ToEnd: not wanted any more, or not recorded
    InUse --> ToEnd: signed out, or somebody else signed in
    InUse --> [*]: Nessa Cloud says this sign-in ended
    ToEnd --> [*]: Nessa Cloud says it ended
```

1. The gateway makes a page address with this device's public keys, and waits up
   to ten minutes for the browser.
2. The answer holds a code. The gateway changes the code for a token, in one call
   that it doesn't cut short. One code is spent at a time.
3. The first step after the answer writes the new sign-in down, whether or not
   somebody still waits for it. Nessa Cloud ends the earlier sign-in of the same
   person on this device as it makes the new one, so there is nothing to go back
   to: the new one takes its place at once. Any other goes on the list of those
   to end, and is left alone there while the attempt decides.
4. The gateway reads the account's name, and decides. A sign-in that is still
   wanted is recorded first. Then one write takes it into use and puts the old
   one on the list. Otherwise nothing changes, and the list ends it.
5. What the service did counts as soon as the gateway knows it, also while the
   vault is locked or can't be written. The gateway works with that and saves it
   with its next write. A decision, such as signing out, counts only once it is
   saved. After a save that failed the gateway reads again, since it may have
   been written all the same.
6. Signing out moves the sign-in to that list too, after the features cleaned
   up. The last request with a token is the one that ends it.
7. The list is worked through at once, and again after a while when Nessa Cloud
   can't be reached, also after a restart.

When Nessa Cloud refuses a token because its sign-in ended, the gateway compares
it with the one in use. Only the same sign-in is dropped. It needs no ending. While
a code is being spent, the refusal waits: it may only mean that the same person
is signing in again.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NoneIsForgotten` | Each sign-in that lives at Nessa Cloud is in use or on the list, from the first step after the answer that made it, for as long as the gateway runs. |
| `EndedIsNotUsed` | A sign-in on the list is never used for anything else. |
| `UsedIsAlive` | The sign-in in use lives at Nessa Cloud, unless somebody removed it, its successor is on its way, or the gateway stopped before it could save that. |
| `NothingWrong` | A cancelled sign-in is never taken into use, none is ended while its attempt decides, and news about an earlier sign-in never drops a later one. |

Each control in
[cloud-sign-in.mjs](../../../../scripts/state-docs/probes/cloud-sign-in.mjs)
takes one step away and breaks a rule.

Two attempts can run at once: one that was cancelled after its code was spent,
and the one the person started next.

## Left out

- The answer to the one call that makes a sign-in is lost, however often it is
  asked for. The gateway then never learns which sign-in it was, and the same
  person's earlier one may have ended. If that one is refused later, the window
  says that Nessa Cloud could not be reached and offers to sign in again, and
  not that somebody removed this computer.
- The gateway stops between the service's answer and a save, because the vault
  was locked or couldn't be written until then. The new sign-in stays on the
  person's list of devices, until they remove it or sign in again as the same
  person. The model keeps such a sign-in apart, as `lost`.
- Work under way when a sign-in ends. See [Sign out of Nessa Cloud while work is
  under way](sign-in-door.md).

## Further reading

- [Nessa Cloud sign-in](../../../../design/features/desktop/nessa-cloud-sign-in.md), the rules and their tests
- [One call to Nessa Cloud](cloud-call.md)
