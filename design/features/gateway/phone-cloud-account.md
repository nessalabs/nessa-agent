# The phone's Nessa Cloud account

## User intent

A person signs in to Nessa Cloud on their phone as they do on a computer. The
phone then shows the one list of their devices, with this phone in it. They can
remove another device there, and pair the phone with a computer on the list
without a code. When they sign out, or remove the phone from another device, it
stops here and at the service, and the phone says which of the two happened.
Computers that were paired already stay paired: each computer decides that by
itself.

## Requirements

- **PHONECLOUD-001**: The phone makes its device id, its signing key and its sealing key once, and keeps them in one keychain item together with its sign-in. They are kept before the service gets them. They stay after signing out. An item that can't be read by this version counts as none, and the phone starts with a new id. A keychain that can't be read now changes nothing.
  Required scenarios: the-id-and-keys-stay-after-signing-out, the-id-and-keys-are-kept-before-the-service-has-them, an-unknown-item-starts-again, a-locked-keychain-changes-nothing
- **PHONECLOUD-002**: Signing in opens the website's device page with this phone's public keys and takes only the answer to this attempt. Closing the page, saying no and an answer for another attempt are told apart, and none of them changes who is signed in. The phone's name fits the contract and has something to see; the website's device page owns that second rule. The phone asks the service at its own address (`serviceUrl`), as a computer does, and never the address of people's pages: the service refuses a code that was signed for another address.
  Required scenarios: a-person-signs-the-phone-in, the-phone-asks-the-service-and-not-the-pages, every-way-the-page-ends-is-told-apart, a-name-the-page-would-refuse-is-iphone
- **PHONECLOUD-003**: The phone works with one sign-in: the last one that was finished and saved. A sign-in that began before the person signed out never signs the phone in, and one that was overtaken by a later one is not finished. When the keychain can't save a step, the phone stays as it was and says so, and a sign-out that wasn't saved stops nothing.
  Required scenarios: signing-out-ends-a-sign-in-that-waits, a-later-sign-in-takes-over, a-step-that-is-not-saved-did-not-happen, a-finished-sign-in-is-kept-although-another-began, a-sign-out-that-is-not-saved-stops-no-sign-in
  Model rules: gateway-phone-cloud-account#SignedOutStaysSignedOut, gateway-phone-cloud-account#TheLatestStays, gateway-phone-cloud-account#WhatIsKeptCounts
- **PHONECLOUD-004**: Each sign-in the phone gives up is ended at the service too: after signing out, after somebody else signed in, and when it couldn't be kept. An end the service hasn't confirmed is kept and asked again, for the last 8 of them. Signed out, the phone sends nothing else.
  Required scenarios: signing-out-ends-it-at-the-service, the-app-ends-it-without-being-asked, signing-out-without-network-is-asked-again, another-person-ends-the-first-ones-sign-in, a-sign-in-that-cannot-be-kept-is-ended, signed-out-sends-nothing-else
  Model rules: gateway-phone-cloud-account#NothingIsLeftBehind
- **PHONECLOUD-005**: When the service no longer knows the phone's sign-in, the phone says that it was signed out from elsewhere, until the person has read it or signs in again. It never says so when the phone itself may have replaced that sign-in, by one whose answer was lost, or whose request arrived late while its code still worked: then it is only signed out. A refusal counts only for the sign-in it was given to.
  Required scenarios: a-removed-phone-says-so-after-a-restart-too, a-late-refusal-does-not-end-a-later-sign-in, a-refusal-while-finishing-is-not-from-elsewhere, a-lost-answer-is-not-from-elsewhere, a-sign-in-that-was-refused-replaces-nothing, a-later-refusal-does-not-undo-a-lost-answer, a-request-that-arrives-late-is-not-from-elsewhere, a-request-that-is-too-late-leaves-no-doubt, a-wrong-clock-does-not-change-the-reason
  Model rules: gateway-phone-cloud-account#ToldOnlyWhenTrue
- **PHONECLOUD-006**: The phone shows the account's devices as the service lists them, and marks itself. A computer can be reached only through what that computer signed. The phone keeps the key and the highest sequence it has seen for each computer of the account that signed where it is reached, 100 at most. None is forgotten to make room: the next one can't be reached. A computer with another key, or an older place, is listed and can't be reached.
  Required scenarios: the-list-marks-this-phone, a-computer-is-reached-only-where-it-signed, a-computer-never-changes-its-key, an-older-place-is-not-used, a-list-of-another-account-is-refused, a-known-computer-is-never-pushed-out, a-computer-that-signed-nothing-is-not-remembered
- **PHONECLOUD-007**: A signed-in phone removes another device by its sign-in. One that is gone already counts as removed. Removing this phone is signing out.
  Required scenarios: another-device-is-removed, a-device-that-is-gone-counts-as-removed, removing-this-phone-signs-it-out
- **PHONECLOUD-008**: The phone introduces itself to a computer on the list with a statement it signs for that computer, and never sends its token to anybody but Nessa Cloud. The computer's owner still approves it ([NDEV-064 to NDEV-067](nessa-cloud-devices.md)).
  Required scenarios: a-signed-in-phone-introduces-itself, signed-out-there-is-no-introduction, a-wrong-clock-does-not-date-an-introduction
- **PHONECLOUD-009**: While somebody is signed in, the phone can ask Nessa Cloud for that person's name and email to show whose account it is. Either may be missing, neither is an id, and neither is kept on the phone. An answer for another account is refused.
  Required scenarios: the-person-is-told, a-person-of-another-account-is-refused

## Who owns what

| Fact | Owner |
|---|---|
| Which sign-ins the account has | Nessa Cloud's device list |
| The phone's id, keys, sign-in, what it still has to end and what it has seen | one keychain item, changed only by `Book` |
| What each step does to that item | the pure `PhoneRecord` |
| Tries, waits, renewing the token and the wrong clock | [the one client](cloud-client.md) |
| Whether a phone may control a computer | that computer's owner |

## Known bounds

- The phone doesn't hold the account key yet. So it takes a computer's key from the list the first time it sees it, and keeps to that one. A list that lied at that moment would name a wrong computer. The owner's approval on the real computer, with the short number both show, is what stops it.
- Signing in to another account forgets the computers of the first one, so it takes their keys anew after signing in there again.
- The minute in which a lost request may still arrive is measured on the phone's clock. A wrong clock makes no difference, but one that is set forward by hand within that minute can make the phone give the wrong reason.
- The phone's own name changes on the list only when it signs in again.

## Plan

- [x] `state` The sign-in's state, its model and its controls.
- [x] `core` The phone's account on the one client, with the device list and removal.
- [x] `introduction` The signed introduction and its check on the computer.
- [ ] `app` The iPhone app's screens, in nessa-ios.

## Verification

- State and model: [A phone's sign-in to Nessa Cloud](../../../docs/state/services/gateway/phone-cloud-account.md), with controls that break each rule.
- `crates/nessa-client-core/tests/nessa_cloud/`: every rule over the client's stand-in service. `orders.rs` runs every order of the steps on the pure record.
- `crates/nessa-device-client/tests/cloud/account.rs`: the object Swift calls, over the same stand-in.
- `crates/nessa-cloud-sealing/tests/introduction.rs`: what the introduction's signature binds, and its exact bytes, which phones and computers of different versions share.
- `crates/nessa-gateway-cloud/tests/nessa_cloud/device_introduction.rs` and `crates/nessa-server/tests/device_pairing/device_introduction.rs` for NDEV-064 to NDEV-067.
- By hand on 2026-12-23: the object Swift calls signed in through the website's real page and the real services running locally (`pnpm local` in nessa-pages), listed, removed another phone, restarted, changed person and signed out. Pairing was run only against the client's stand-in service.
