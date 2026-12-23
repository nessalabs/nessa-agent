# One client for Nessa Cloud

## User intent

A person signs in once on a computer or phone, and everything Nessa does with
Nessa Cloud then works the same way: publishing, copies, shared documents, the
device list. A wrong clock, a bad network or a lost answer is handled for them.
When they sign out, or remove the device from another one, it stops everywhere at
once. When Nessa can't tell whether a change arrived, it says so and never says
"nothing happened".

## Requirements

- **CLOUDCALL-001**: Each try is signed again by the device, over exactly the address, method, path, query and bytes that are sent, as the [device contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md) says. The token and the proof go only to the address the client was made for: a redirect is never followed. Without the device's key nothing is sent.
  Required scenarios: a-request-is-signed-as-the-contract-says, a-token-is-read-as-the-contract-says, only-an-origin-is-an-address, the-path-is-signed-as-it-is-sent, what-is-sent-over-http-is-what-was-signed, a-redirect-is-never-followed, nothing-is-sent-without-the-devices-key
- **CLOUDCALL-002**: A try that got no answer is repeated with the same bytes, so with the same request id. The number of tries, each wait, and the time after which no try starts are bounded. `slow_down` waits exactly as long as the service says, or ends the call at once when that is too long, and hands the wait to the caller.
  Required scenarios: a-lost-answer-is-asked-for-again-with-the-same-change, no-network-ends-soon-and-did-nothing, a-day-without-network-needs-no-new-sign-in, slow-down-waits-as-long-as-the-service-says, a-wait-that-is-too-long-is-told-at-once, a-client-that-may-not-try-is-not-made
  Model rules: gateway-cloud-call#MadeOnce, gateway-cloud-call#FewTries
- **CLOUDCALL-003**: On `clock_off` the client learns how far this device's clock is from the service's, and tries again once. It keeps the difference for later calls and never changes the device's clock. A second `clock_off` in one call ends the call.
  Required scenarios: a-wrong-clock-is-set-once-and-stays-set, a-service-that-never-agrees-ends-the-call
- **CLOUDCALL-004**: Every failure says whether the change may have happened. "No" is said only when every try either never left or was refused. An answer that can't be read, and one try without an answer, make it "unknown" for the rest of the call. A refusal comes back as the contract's own type; a code this version doesn't know comes back as its code.
  Required scenarios: a-refusal-says-if-an-earlier-try-can-still-count, answers-outside-the-contract-are-never-guessed, the-transport-says-whether-a-request-left, every-way-to-fail-is-told-truly
  Model rules: gateway-cloud-call#NotDoneIsTrue, gateway-cloud-call#DoneIsTrue
- **CLOUDCALL-005**: A call belongs to the sign-in it began with. When that ends, the call ends at once, also while it signs, sends or waits, and no later try goes out as somebody else. When the service says the sign-in is over, its owner is told once.
  Required scenarios: nothing-is-sent-after-the-sign-in-ended, a-sign-in-that-ends-ends-its-upload, an-answer-that-comes-as-the-sign-in-ends-is-not-told, a-later-try-is-never-made-as-somebody-else, a-removed-device-hears-it-once-and-its-owner-is-told, a-sign-in-can-end-at-every-moment
  Model rules: gateway-cloud-call#OnlyForItsSignIn
- **CLOUDCALL-006**: Signing in opens the sign-in page with this device's public keys, and accepts only an answer that is locked for this attempt, brought back to a local address or pasted. The one-time code is exchanged with the device's signature. A token is believed only when it names this device and the account the answer names.
  Required scenarios: a-sign-in-is-promised-and-signed-as-the-contract-says, a-person-signs-a-device-in, a-pasted-answer-works-without-a-return-address, another-attempts-answer-is-refused, a-late-or-wrongly-signed-code-is-not-found, an-answer-for-another-device-is-not-believed
- **CLOUDCALL-007**: A signed-in device lists the account's devices, says its own name and where it is reached, and ends a sign-in. Where a device is reached is believed only with that device's signature. Signing out counts as done when the service no longer knows the sign-in, and says so when the service can't be reached.
  Required scenarios: a-reach-is-signed-and-checked-as-the-contract-says, a-device-says-where-it-is-reached-and-others-can-check-it, signing-out-is-done-also-when-its-answer-was-lost, signing-out-without-network-is-told, a-device-removes-another-one-by-its-sign-in
- **CLOUDCALL-008**: A token that is 30 days old is renewed before the next call, once for all calls that wait for it. A renewal that fails holds nothing up and is tried again after an hour, since the old token still counts. Only a token for the same sign-in is kept.
  Required scenarios: an-old-token-is-renewed-before-anything-else-and-once, a-renewal-that-fails-holds-nothing-up, a-token-for-another-sign-in-is-not-kept, a-token-that-cannot-be-kept-holds-nothing-up, a-removed-device-hears-it-from-the-renewal, a-wrong-clock-does-not-renew-forever

## Who owns what

| Fact | Owner |
|---|---|
| Shapes, paths and refusal codes | the contract, through `nessa-cloud-contract` |
| Bytes of a signature and a lock | `nessa-cloud-sealing` |
| Try again, wait or stop; whether a change may have happened | `nessa-cloud-client-core` |
| Signing, sending, renewing, the clock's difference | `nessa-cloud-client` |
| Whether a sign-in still counts, and where its token and key are kept | the caller, behind the `SignIn` and `DeviceKey` ports |
| Request ids of one change | the caller, who repeats a change with the id it began with |

## Plan

- [x] `client` The client, its ports and a stand-in service that checks every signature and fails on demand.
- [ ] `gateway` Sign in and out with the device's token, and hand every gateway feature this client.
- [ ] `guard` A check that only this client's adapter names the service's address or sends to it.

## Left out

- One pause per account across calls. `slow_down` holds for the call that heard it.
- Streams. Events and live documents keep their own connections until they move.

## Verification

- State and model: [One call to Nessa Cloud](../../../docs/state/services/gateway/cloud-call.md), with controls that break each rule.
- Kani: `crates/nessa-cloud-client-core/src/*_proofs.rs` for CLOUDCALL-002, 003 and 004.
- `crates/nessa-cloud-client/tests/client/`: the contract's vectors, every rule over the stand-in service, and the HTTP adapter over a real socket. `breaking.rs` runs every order of three failures, and ends the sign-in at every moment of two.
