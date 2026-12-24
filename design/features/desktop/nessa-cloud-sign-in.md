# Nessa Cloud sign-in

## User intent

A person signs this computer in to Nessa Cloud from `Settings › Connections › Accounts › Nessa Cloud`. One button opens the sign-in page in their own browser, where passkeys and earlier sign-ins work. They come back, and everything that uses Nessa Cloud works: publishing, copies, shared documents, webhooks and the list of devices.

They can sign out here, or remove this computer from another device. Either way it stops at once, and no sign-in is left behind on their list.

## Requirements

- **NCLOUD-001**: The sign-in page is told this device, its kind, its name and its public keys, and nothing secret. Its answer counts only for the sign-in that asked: the gateway makes a new `state` and a new key pair for every sign-in, and an answer that names another `state`, or is locked for another one, is refused. What the window hears about the account keeps to the bounds of the wire.
  Required scenarios: an-answer-counts-only-for-the-sign-in-that-asked, the-page-learns-who-asks-and-nothing-secret, the-window-is-told-no-more-than-the-wire-holds, an-address-said-twice-is-no-setting
- **NCLOUD-002**: Each start, end, cancel and sign-out is written to the private record before it is reported, without a secret, and belongs to the unlock of the vault it began in. A vault that locked meanwhile keeps nobody signed in. A sign-in ends after ten minutes without an answer, and each end says why: refused by the person, not a good answer, no way to reach Nessa Cloud, not kept, or not recorded. Whoever works under a sign-in is told before it ends, and again when it has ended, however the sign-out itself ends. The name of the account is shown when it can be read, and holds nothing up when it can’t.
  Required scenarios: a-sign-in-is-saved-and-recorded, a-name-that-cannot-be-read-holds-nothing-up, each-way-not-to-sign-in-says-why, a-browser-that-never-comes-back-ends-the-sign-in, a-vault-that-locked-meanwhile-keeps-nobody-signed-in, every-end-of-a-sign-out-is-told-after-all-that-leave, a-sign-in-that-is-replaced-or-stopped-is-recorded
- **NCLOUD-003**: `Settings › Connections › Accounts › Nessa Cloud` opens a Nessa dialog with one button, which opens the sign-in page in the person’s browser. The dialog waits until the computer is signed in, can open the page again and can cancel. It then shows the account and how to sign out. The window never holds a token.
  Required scenarios: modal-opens-the-sign-in-page-in-the-browser, waiting-polls-to-connected-and-disconnects
- **NCLOUD-004**: The device and its two keys are made once for each vault. They, the token and the list of sign-ins still to be ended stay in the vault, and in no record and no answer to the window.
  Required scenarios: a-sign-in-survives-the-vault-and-stays-out-of-the-records
- **NCLOUD-005**: The browser’s answer comes after the `#` of a local address, so no server sees it. The page at that address posts it back to this computer. A request that isn’t whole, is too large, or says a field twice is refused.
  Required scenarios: the-browsers-answer-is-read-whole-or-not-at-all
- **NCLOUD-006**: No sign-in is left behind at Nessa Cloud. Each one the gateway was given is written down in the first step after the answer, before anything else is decided. The same person’s earlier sign-in on this computer ended as the new one was made, so the new one takes its place at once, and signing in again never leaves nobody signed in. Any other goes on the list of those to end, and leaves that list for use only when it is still wanted and was recorded. What the gateway knows counts also while the vault is locked or can’t be written, and is saved with the next write. A save that failed is looked at again, since it may have been written. The list is worked through at once and then every ten minutes, also after a restart, and a sign-in leaves it only when Nessa Cloud says that it ended.
  Required scenarios: a-sign-in-is-written-down-before-anything-else, signing-in-again-never-leaves-nobody, a-sign-in-nobody-wants-any-more-is-given-back, a-sign-in-that-could-not-be-recorded-changes-nobody, a-locked-vault-spends-no-code, a-vault-that-locks-during-the-last-look-spends-no-code, a-save-that-says-no-is-looked-at-again, signing-out-ends-the-sign-in-at-the-service, a-sign-out-without-network-is-finished-later, a-stopped-renewal-never-brings-a-sign-in-back, signing-in-as-somebody-else-ends-the-earlier-sign-in, no-order-of-changes-forgets-a-sign-in
  Model rules: gateway-cloud-sign-in#NoneIsForgotten, gateway-cloud-sign-in#EndedIsNotUsed, gateway-cloud-sign-in#UsedIsAlive
- **NCLOUD-007**: When Nessa Cloud says that a sign-in is over, because the person removed this computer on another device, the gateway signs out, takes its connections and keys with it, and says so. That holds at once, also when it can’t be saved yet, and nobody asks with that sign-in again. When the answer to signing in again was lost, a refusal says that Nessa Cloud could not be reached, and not that the computer was removed. News about an earlier sign-in never ends a later one, and a refusal that comes while a code is being spent is judged after the answer.
  Required scenarios: a-removed-device-is-signed-out-here-and-says-so, a-removal-that-could-not-be-saved-is-known-at-once, a-lost-answer-is-not-told-as-a-removal, a-late-no-never-ends-the-sign-in-that-came-after, a-no-heard-while-signing-in-again-removes-nobody
  Model rules: gateway-cloud-sign-in#NothingWrong

## Plan

- [x] `protocol` `nessaCloud.{status,signIn,cancelSignIn,disconnect}` under `cloud.manage`, and the addresses in `protocol/defaults/nessa-cloud.json`.
- [x] `gateway` Sign in and out with the device's token through [the one client](../gateway/cloud-client.md); the sign-ins, the device and its keys in the vault; the local address that takes the answer.
- [x] `desktop` `NessaCloudRow` and `NessaCloudSignInDialog` in `src/desktop/settings`.
- [ ] `paste` Paste the answer from another computer's browser, for a computer without one.

## Left out

- One code is spent at a time. On a bad network a sign-in that was cancelled late can use up the minute of the next one’s code, which then has to start again.
- Somebody who knows the account’s id can keep the queue of [introductions](../gateway/nessa-cloud-devices.md) full, so that the person’s own phone hears `unavailable` for as long. The code on both screens still works.

## Verification

- State and model: [Sign in to Nessa Cloud, and out of it](../../../docs/state/services/gateway/cloud-sign-in.md), with a control that breaks each rule.
- `crates/nessa-gateway-cloud/tests/nessa_cloud/sign_in.rs`, over the client's stand-in service, which checks every signature. `no-order-of-changes-forgets-a-sign-in` walks every order of changes to three kept sign-ins, two of them by the same person.
- `src/desktop/settings/ui/nessa-cloud-row.test.tsx`, and the window story `NCLOUD-003`.
