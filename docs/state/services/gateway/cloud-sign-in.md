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
  - crates/nessa-gateway/src/nessa_cloud/application/connections.rs
  - crates/nessa-gateway/src/nessa_cloud/domain/sign_ins.rs
  - crates/nessa-gateway/src/nessa_cloud/infrastructure/vault_store.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CloudSignIn.tla
  config: tla/services/gateway/CloudSignIn.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T13:15:50.164Z
  config: tla/services/gateway/CloudSignIn.cfg
  modelDigest: 37ef1dba7694fe50fd6a466c076ee32bad19349853d84f2081f16f9a99453d8a
  states: 1175
  held:
    - TypeOK
    - NoneIsForgotten
    - EndedIsNotUsed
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
    Finishing --> InUse: still wanted, and saved
    Finishing --> ToEnd: not wanted any more, or not saved
    InUse --> ToEnd: signed out, or signed in again
    InUse --> [*]: Nessa Cloud says this sign-in ended
    ToEnd --> [*]: Nessa Cloud says it ended
```

1. The gateway makes a page address with this device's public keys, and waits up
   to ten minutes for the browser.
2. The answer holds a code. The gateway changes the code for a token, in one call
   that it doesn't cut short: whoever cancels now makes the sign-in unwanted, and
   it is ended as soon as it is known.
3. One write to the vault takes the new sign-in into use and puts the old one on
   the list of those to end.
4. Signing out moves the sign-in to that list too, after the features cleaned
   up. The last request with a token is the one that ends it.
5. The list is worked through at once, and again after a while when Nessa Cloud
   can't be reached, also after a restart.

When Nessa Cloud refuses a token because its sign-in ended, the gateway compares
it with the one in use. Only the same sign-in is dropped. It needs no ending.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `NoneIsForgotten` | Each sign-in that lives at Nessa Cloud is in use, on the list, or in the hands of the attempt. |
| `EndedIsNotUsed` | A sign-in on the list is never used for anything else. |
| `NothingWrong` | A cancelled sign-in is never taken into use, and news about an earlier sign-in never drops a later one. |

Each control in
[cloud-sign-in.mjs](../../../../scripts/state-docs/probes/cloud-sign-in.mjs)
takes one step away and breaks a rule.

Two attempts can run at once: one that was cancelled after its code was spent,
and the one the person started next.

## Left out

- The answer to the one call that makes a sign-in is lost, however often it is
  asked for. The gateway then never learns which sign-in it was. It stays on the
  person's list of devices, and the next sign-in of the same person on this
  device ends it.
- The gateway stops between the service's answer and the write. That sign-in
  stays on the person's list of devices. Signing in again as the same person ends
  it, and so does removing it from the list.
- The vault is locked when an unwanted sign-in is known. The gateway tries to end
  it at once, a few times, from memory.
- Work under way when a sign-in ends. See [Sign out of Nessa Cloud while work is
  under way](sign-in-door.md).

## Further reading

- [Nessa Cloud sign-in](../../../../design/features/desktop/nessa-cloud-sign-in.md), the rules and their tests
- [One call to Nessa Cloud](cloud-call.md)
