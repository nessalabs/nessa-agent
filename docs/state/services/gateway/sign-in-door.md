---
id: gateway-sign-in-door
title: Sign out of Nessa Cloud while work is under way
kind: statechart
status: implemented
parent: gateway
summary: One pass says whether a sign-in to Nessa Cloud still counts. Signing
  out gives no new pass, waits for the work that holds one, stops what takes too
  long, and only then takes the sign-in away.
sources:
  - crates/nessa-account-key-core/src/sign_in_door.rs
  - crates/nessa-account-key/src/application/signed_in.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/application/connections.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/application/held.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/application/sign_ins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SignInDoor.tla
  config: tla/services/gateway/SignInDoor.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T09:57:57.996Z
  config: tla/services/gateway/SignInDoor.cfg
  modelDigest: 9932a76a874f0655c8e041130cfd75c6793411fcdf423a27327e8063912c882e
  states: 389
  held:
    - TypeOK
    - NothingChangedForAnother
    - HeldSignInStays
    - ThePassIsForWhoIsSignedIn
    - NoPassWhileItEnds
    - SignOutEnds
  broke: []
  unchecked: []
---
# Sign out of Nessa Cloud while work is under way

A person signs out, or signs in as somebody else, while their computer works for
them. That work must not end up with the next person, and its history must not
say less than what happened.

## Who decides

`SignedIn` is the one place that says whether a sign-in counts. It gives a
**pass** with a number that is never used again. Signing in makes a new number,
and so does opening the vault, also for the same person.

| Who | What they may do |
|---|---|
| Work with a pass | Say whom it is for. Ask to hold it. |
| Work that **holds** its pass | Use the account's token, and keep what comes back. |
| Signing out | Shut the door, and wait for those who hold. |

## The order

```mermaid
stateDiagram-v2
    [*] --> None
    None --> Open: the vault was read, and names somebody
    Open --> Shut: somebody signs out, or signs in over this
    None --> Shut: somebody signs out before the vault was read
    Shut --> None: the sign-in changed, or could not be changed
    Open --> None: the vault was locked
```

1. The request to sign out is on record.
2. The door is shut. Nobody gets a pass or holds one from here on.
   Upkeep of the account key stops between two of its steps. A change that
   somebody asked for goes on to its end.
3. Work that holds its pass has 10 seconds to end. Then it is told to stop, and
   has 2 more.
4. Signing out: each feature cleans up in the cloud, with the token it is handed.
   Signing in over a sign-in leaves the cloud as it is.
5. The vault forgets the sign-in. The next pass has a new number.

When the vault can't forget it, the same person stays signed in, with a new pass.

A read of the vault that began before the door was shut opens nothing, also when
it ends after the sign-out. Whoever waits for such a read stops waiting when
the door is shut, so work that keeps a lock while it reads can't hold up the
sign-out that needs that lock.

Who asks for something while the door is shut is told that nobody is signed in.
A change is refused on record, with the account that is leaving.

## Rules the model checks

Two people, two pieces of work, two passes.

| Rule | Meaning |
|---|---|
| `NothingChangedForAnother` | No change is made for somebody who is not signed in now. |
| `HeldSignInStays` | While work holds its pass, its person stays signed in. |
| `NoPassWhileItEnds` | No read of the vault opens the door while a sign-in ends. |
| `ThePassIsForWhoIsSignedIn` | An open door gives a pass for the person the vault names, also when a read began before a sign-out and ends after it. |
| `SignOutEnds` | A sign-out comes to its end, when work stops once it is told to. |

Each control in
[sign-in-door.mjs](../../../../scripts/state-docs/probes/sign-in-door.mjs)
takes one step away and breaks a rule.

## Left out

- A locked vault. It ends the pass at once and waits for nobody, and the stores
  refuse to write for an earlier opening.
- Work that ignores being told to stop. `HeldSignInStays` doesn't hold for it. After 12 seconds the sign-out goes on
  without it. It can't write to the stores, and nobody gets its answer. What it
  already sent can still arrive.
- A change that is refused while a sign-out is under way, before anything has read
  that sign-in since the vault was opened. It isn't on record, because nobody has
  asked who is leaving.
- What each feature does with its pass. Reading and sending copies, live
  documents, publishing, the device list, web hooks and usage all hold one. Their
  own tests sign out while they work.

## Further reading

- [The account key in the app](../../../../design/features/gateway/account-key-connection.md), the rules and their tests
- [When the gateway works on the account key](account-key-upkeep.md)
