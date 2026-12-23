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
  date: 2026-12-23T13:09:58.865Z
  config: tla/services/gateway/PhoneCloudAccount.cfg
  modelDigest: 446b0557482afe7e4af3670058381d139da14fa798085f8ac471c056f802bc28
  states: 1938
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
together with the sign-in it works with. They are saved before the service gets
them, so a sign-in whose answer was lost never leaves a second phone on the list. This page follows that sign-in.

## The sign-in on the phone

```mermaid
stateDiagram-v2
    [*] --> SignedOut
    SignedOut --> SignedIn: a sign-in was finished and saved
    SignedIn --> SignedIn: a later sign-in was finished and saved
    SignedIn --> SignedOut: the person signs out
    SignedIn --> EndedElsewhere: the service refuses this sign-in
    SignedIn --> SignedOut: refused, and a lost answer may have replaced it
    EndedElsewhere --> SignedIn: a sign-in was finished and saved
    EndedElsewhere --> SignedOut: the person has read it
```

Each step is saved before it counts. When the keychain can't save it, the phone
stays as it was and says so. Three things count at once, because they are true
whether the phone can write them down or not: the service refused the sign-in,
the service finished one that the phone could not keep, and what the phone saw
of a computer.

Signing in again as the same person replaces the earlier sign-in at the service
before the phone has the new one, and the phone can't know yet whose sign-in it
is. So before it finishes one, it notes that the sign-in it works with may be
replaced. The note goes when the service says no, or when the new one is for
somebody else. It stays when the answer never came. The request may then still
reach the service while its code works, one minute, and replace a later sign-in
too. So a sign-in that is finished within that minute carries the note from the
start. A refusal with that note
signs the phone out without a reason, since "removed somewhere else" may be untrue.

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
one mishap: a lost answer, a removal from another device, or a keychain that fails. Refusals can arrive late, and
so can the request whose answer was lost.

| Rule | Meaning |
|---|---|
| `NothingIsLeftBehind` | The phone works with each sign-in the service lists for it, or is ending it. |
| `SignedOutStaysSignedOut` | A sign-in that began before the person signed out never signs the phone in. |
| `TheLatestStays` | An earlier sign-in never takes the place of a later one, and a finished one is never dropped. |
| `ToldOnlyWhenTrue` | "Ended somewhere else" is said only when it was. |
| `WhatIsKeptCounts` | The phone replaces the sign-in it works with only while another finishes or after a mishap, and never without the note that it may have. |

Each control in
[phone-cloud-account.mjs](../../../../scripts/state-docs/probes/phone-cloud-account.mjs)
takes one step of care away and breaks a rule.

## Left out

- What ends a sign-in whose answer never came, also when the phone is closed between the service's answer and the save. The service then lists a sign-in that no phone has. It ends when the same person signs in
  again, when it is removed from the list, or after 90 days.
- A closed phone whose keychain failed. What it was still ending is lost with it,
  in the same way.
- A phone clock that is set forward by hand in the minute after a lost answer.
- One call to the service. [One call to Nessa Cloud](cloud-call.md) has that.

## Further reading

- [The phone's Nessa Cloud account](../../../../design/features/gateway/phone-cloud-account.md), the rules and their tests
- [Pair a phone introduced by its Nessa Cloud account](account-introduced-phone.md)
