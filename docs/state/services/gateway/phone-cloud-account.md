---
id: gateway-phone-cloud-account
title: A phone's sign-in to Nessa Cloud
kind: statechart
status: implemented
parent: gateway
summary: A phone keeps one sign-in, ends each one it no longer uses at the
  service too, and says that it was removed somewhere else only when it was.
sources:
  - crates/nessa-client-core/src/nessa_cloud/domain/record.rs
  - crates/nessa-client-core/src/nessa_cloud/application/book.rs
  - crates/nessa-client-core/src/nessa_cloud/application/cloud.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/PhoneCloudAccount.tla
  config: tla/services/gateway/PhoneCloudAccount.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-23T11:08:23.362Z
  config: tla/services/gateway/PhoneCloudAccount.cfg
  modelDigest: def963422afc0c370dacb642d28eb24d5f7ba803f32c665297a2b0640e8b9a7f
  states: 1487
  held:
    - TypeOK
    - NothingIsLeftBehind
    - SignedOutStaysSignedOut
    - TheLatestStays
    - ToldOnlyWhenTrue
    - WhatIsKeptCounts
  broke: []
  unchecked: []
---
# A phone's sign-in to Nessa Cloud

The phone is a device like any other
([device contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md)).
It makes its id and its two keys once and keeps them in one keychain item,
together with the sign-in it works with. This page follows that sign-in.

## The sign-in on the phone

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> SignedIn: a sign-in was finished and saved
    SignedIn --> SignedIn: a later sign-in was finished and saved
    SignedIn --> SignedOut: the person signs out
    SignedIn --> EndedElsewhere: the service refuses this sign-in
    EndedElsewhere --> SignedIn: a sign-in was finished and saved
    EndedElsewhere --> SignedOut: the person has read it
```

Each step is saved before it counts. When the keychain can't save it, the phone
stays as it was and says so. The one exception is `EndedElsewhere`: the service
has ended the sign-in whether the phone can write that down or not.

Signing in again as the same person replaces the earlier sign-in at the service
before the phone has the new one. So a refusal that comes while a sign-in is
finishing waits until that is over, and counts only when the phone still works
with the refused one.

## One sign-in from the browser to the phone

```mermaid
stateDiagram-v2
    [*] --> Browser
    Browser --> Finishing: it is still the last one that began, and no other is finishing
    Browser --> Over: closed, refused, or a later one began
    Finishing --> Kept: saved
    Finishing --> Leaving: the person signed out meanwhile, or it can't be saved
    Kept --> Leaving: the person signs out, or somebody else signs in
    Kept --> Over: signed in again as the same person, or removed elsewhere
    Leaving --> Over: the service confirms that it ended
    Over --> [*]
```

A sign-in that the phone gives up is `Leaving` until the service confirms its
end. It is asked again when the app opens, and after each
time the app signs in, signs out, reads the list or removes a device. Signed
out, that is all the phone sends.

## Rules the model checks

Three sign-ins, the second as the same or as another person, one sign-out, and either
a keychain that fails or a removal from another device. Refusals can arrive late.

| Rule | Meaning |
|---|---|
| `NothingIsLeftBehind` | The phone works with each sign-in the service lists for it, or is ending it. |
| `SignedOutStaysSignedOut` | A sign-in that began before the person signed out never signs the phone in. |
| `TheLatestStays` | An earlier sign-in never takes the place of a later one. |
| `ToldOnlyWhenTrue` | "Ended somewhere else" is said only when it was, or when a failing keychain cost the sign-in. |
| `WhatIsKeptCounts` | The phone never ends the sign-in it works with by its own doing. |

Each control in
[phone-cloud-account.mjs](../../../../scripts/state-docs/probes/phone-cloud-account.mjs)
takes one step of care away and breaks a rule.

## Left out

- An answer to finishing that never comes, and the phone being closed between the service's answer and the save. The service then lists a sign-in that no phone has. It ends when the same person signs in
  again, when it is removed from the list, or after 90 days.
- A closed phone whose keychain failed. What it was still ending is lost with it,
  in the same way.
- One call to the service. [One call to Nessa Cloud](cloud-call.md) has that.

## Further reading

- [The phone's Nessa Cloud account](../../../../design/features/gateway/phone-cloud-account.md), the rules and their tests
- [Pair a phone introduced by its Nessa Cloud account](account-introduced-phone.md)
