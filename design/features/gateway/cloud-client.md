# One client for Nessa Cloud

## User intent

A person signs in once on a computer or phone, and everything Nessa does with
Nessa Cloud then works the same way: publishing, copies, shared documents, the
device list. A wrong clock, a bad network or a lost answer is handled for them.
When they sign out, or remove the device from another one, it stops everywhere at
once. When Nessa can't tell whether a change arrived, it says so and never says
"nothing happened".

## Requirements

- **CLOUDCALL-001**: Each try is signed again by the device, over exactly the address, method, path, query and bytes that are sent, as the [device contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/devices/devices.md) says. The token and the proof go only to the address the client was made for: a redirect is never followed, and a proxy never sees a request to this computer. Without the device's key nothing is sent.
  Required scenarios: a-request-is-signed-as-the-contract-says, a-token-is-read-as-the-contract-says, only-an-origin-is-an-address, the-path-is-signed-as-it-is-sent, what-is-sent-over-http-is-what-was-signed, a-redirect-is-never-followed, a-proxy-never-sees-a-request-to-this-computer, nothing-is-sent-without-the-devices-key
- **CLOUDCALL-002**: A try that got no answer is repeated with the same bytes, so with the same request id. The number of tries, each wait, and the time after which no try starts are bounded, with more time for a large file, and a call ends also when the network never answers. A kept request id can be read again after a restart. `slow_down` waits exactly as long as the service says, or ends the call at once when that is too long, and hands the wait to the caller.
  Required scenarios: a-lost-answer-is-asked-for-again-with-the-same-change, no-network-ends-soon-and-did-nothing, a-day-without-network-needs-no-new-sign-in, slow-down-waits-as-long-as-the-service-says, a-wait-that-is-too-long-is-told-at-once, a-client-that-may-not-try-is-not-made, a-transport-without-limits-still-ends, a-long-upload-is-tried-again-too, a-long-download-has-time-for-another-try, a-silent-network-ends-a-try, a-kept-request-id-is-read-again
  Model rules: gateway-cloud-call#MadeOnce, gateway-cloud-call#FewTries
- **CLOUDCALL-003**: On `clock_off` the client learns how far this device's clock is from the service's, and tries again once. It keeps the difference for later calls and never changes the device's clock. A second `clock_off` in one call ends the call.
  Required scenarios: a-wrong-clock-is-set-once-and-stays-set, a-clock-before-1970-is-set-too, a-service-that-never-agrees-ends-the-call
- **CLOUDCALL-004**: Every failure says whether the change may have happened. "No" is said only when every try either never left or was refused. An answer that can't be read, any server error (5xx) whatever its body says, and one try without an answer make it "unknown" for the rest of the call. A refusal comes back as the contract's own type; a code this version doesn't know comes back as its code.
  Required scenarios: a-refusal-says-if-an-earlier-try-can-still-count, answers-outside-the-contract-are-never-guessed, an-answer-without-a-body-is-a-success, the-transport-says-whether-a-request-left, every-way-to-fail-is-told-truly
  Model rules: gateway-cloud-call#NotDoneIsTrue, gateway-cloud-call#DoneIsTrue
- **CLOUDCALL-005**: A call belongs to the sign-in it began with. When that ends, the call ends at once, also while it signs, sends or waits, and no later try goes out as somebody else. Another sign-in in the same place ends it too: that one is never told, renewed or signed out for this call. When the service says the sign-in is over, its owner is told once, however many calls hear it.
  Required scenarios: nothing-is-sent-after-the-sign-in-ended, a-sign-in-that-ends-ends-its-upload, an-answer-that-comes-as-the-sign-in-ends-is-not-told, a-later-try-is-never-made-as-somebody-else, another-sign-in-in-its-place-ends-the-call, the-owner-is-told-once-for-calls-at-the-same-time, a-removed-device-hears-it-once-and-its-owner-is-told, a-sign-in-can-end-at-every-moment
  Model rules: gateway-cloud-call#OnlyForItsSignIn
- **CLOUDCALL-006**: Signing in opens the sign-in page with this device's public keys, and accepts only an answer that is locked for this attempt, brought back to a local address or pasted. The one-time code is exchanged with the device's signature. A token is believed only when it names this device and the account the answer names.
  Required scenarios: a-sign-in-is-promised-and-signed-as-the-contract-says, a-person-signs-a-device-in, a-pasted-answer-works-without-a-return-address, another-attempts-answer-is-refused, a-late-or-wrongly-signed-code-is-not-found, an-answer-for-another-device-is-not-believed, a-key-that-never-answers-ends-the-sign-in
- **CLOUDCALL-007**: A signed-in device lists the account's devices, says its own name and where it is reached, and ends a sign-in. Where a device is reached is believed only with that device's signature. Signing out needs only the token and the key, so it still works after the gateway ended the sign-in. It is done when the service names this sign-in as ended, or no longer knows it. Removing a device for good is asked for by its sign-in, from a device that is signed in. When the service can't be reached, the caller is told, and keeps both for the next try.
  Required scenarios: a-reach-is-signed-and-checked-as-the-contract-says, a-device-says-where-it-is-reached-and-others-can-check-it, signing-out-is-done-also-when-its-answer-was-lost, signing-out-believes-only-the-services-own-answer, signing-out-without-network-is-told, a-device-removes-another-one-by-its-sign-in
- **CLOUDCALL-008**: A token that is 30 days old is renewed before the next call. Other calls go on with the old token, which still counts, so nobody waits for a renewal but the call that makes it, and that one for 10 seconds at most. A renewal that fails is tried again after an hour. Only a token for the same sign-in is kept.
  Required scenarios: an-old-token-is-renewed-before-anything-else-and-once, a-renewal-that-fails-holds-nothing-up, a-renewal-that-hangs-holds-nothing-up, a-token-for-another-sign-in-is-not-kept, a-token-that-cannot-be-kept-holds-nothing-up, a-removed-device-hears-it-from-the-renewal, a-wrong-clock-does-not-renew-forever
- **CLOUDCALL-009**: A socket is opened with a signed request, under the same rules as any call, and carries text. It belongs to the sign-in it was opened with: when that ends, nothing more is told or sent and the connection is dropped, also when it is still opening. It closes once and keeps saying the same reason: the sign-in ended, the service closed it and with which code, the connection broke, nothing answered, or a message was no text or too long. The client sends the text `ping` every 25 seconds as long as each one is answered, as the [live contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/live/live.md) asks, and closes a socket that hears not one byte for 50 seconds after one, with more time for a large message on its way out. What had arrived is told before the end, also when sending broke. A message is taken whole or not at all, and only reading says why a socket closed. Opening another socket is the caller's decision.
  Required scenarios: a-socket-is-opened-with-a-signed-request, an-opening-that-fails-is-told-like-any-call, a-socket-ends-with-its-sign-in, another-sign-in-never-takes-it-over, a-renewed-token-keeps-it-open, a-socket-that-opens-too-late-is-dropped, a-socket-says-once-why-it-closed, a-removed-device-loses-its-sockets, a-quiet-socket-stays-open-while-it-is-answered, a-service-that-stops-answering-closes-it, a-busy-socket-still-pings, a-socket-lives-on-while-nobody-reads, a-reader-that-falls-behind-loses-nothing, a-reader-can-stop-waiting-and-lose-nothing, a-socket-works-over-a-real-connection, only-a-real-agreement-opens-a-socket, a-message-is-taken-whole-or-not-at-all, a-line-that-takes-nothing-ends-however-it-is-read, a-large-message-has-time-to-leave, what-arrived-is-told-although-sending-failed, closing-never-waits-for-long, a-socket-never-asks-for-http-2, a-message-that-arrives-slowly-is-waited-for, a-long-message-on-a-slow-line-is-no-silence, a-large-message-on-its-way-is-no-silence, it-listens-while-a-message-waits-to-leave, sending-never-waits-forever, what-arrived-is-told-before-silence-ends-it, nothing-that-arrived-is-told-after-the-sign-in-ended, closing-sends-nothing-after-the-sign-in-ended, a-pong-that-cannot-leave-hides-nothing, a-goodbye-is-answered, what-arrived-is-told-although-the-connection-was-reset, closing-cuts-nothing-off, a-flood-of-messages-does-not-hold-back-what-is-sent, a-socket-that-ended-keeps-no-connection
  Model rules: gateway-cloud-socket#OnlyForItsSignIn, gateway-cloud-socket#ClosedForGood, gateway-cloud-socket#ArrivedIsTold, gateway-cloud-socket#FewPings, gateway-cloud-socket#NeverStuck, gateway-cloud-socket#SilenceEnds, gateway-cloud-socket#NothingStaysOpen
- **CLOUDCALL-010**: Only this client's adapter sends to Nessa Cloud, and only it and the contract name the service's host or a path of it. The architecture check refuses anything else in the product's code. The two compositions, the gateway's and the phone's, hand the client the one address from the released settings, which is apart from the address where people's pages open. Webhooks are left out until they move to their new inbox.
  Required scenarios: a-route-of-the-contract-is-filled-in-whole, the-service-is-apart-from-where-pages-open
- **CLOUDCALL-011**: Through the real gateway, a person signs in, publishes a page with a link, and removes this computer from another device while it publishes again. The next call it makes is refused, the gateway says that nobody is signed in, and what was online stays as it was. After signing in again the page and its link are back, and nothing was published twice.
  Required scenarios: signed-in-published-and-removed

## Who owns what

| Fact | Owner |
|---|---|
| Shapes, paths and refusal codes | the contract, through `nessa-cloud-contract` |
| Bytes of what is signed and locked | `nessa-cloud-sealing` |
| Try again, wait or stop; whether a change may have happened | `nessa-cloud-client-core` |
| Signing, sending, renewing, the clock's difference | `nessa-cloud-client` |
| When a socket pings and when silence ends it | `nessa-cloud-client-core` |
| When to open a socket again after it closed | the caller |
| Whether a sign-in still counts, and where its token and key are kept | the caller, behind the `SignIn` and `DeviceKey` ports. One `SignIn` is one sign-in for good: the next one gets its own |
| One renewal at a time, and telling the owner once | the `SignedInClient`. Composition makes one for each sign-in, and features share its clones |
| The highest reach sequence seen from a device | the caller that keeps the device list. This client checks only the signature |
| Request ids of one change | the caller, who repeats a change with the id it began with |

## Plan

- [x] `client` The client, its ports and a stand-in service that checks every signature and fails on demand.
- [x] `gateway` Sign in and out with the device's token ([rules](../desktop/nessa-cloud-sign-in.md)).
- [x] `guard` A check that only this client's adapter sends to the service (CLOUDCALL-010).
- [x] `callers` Publishing, copies, account key, builders, shared documents, directory and usage use this client. Their own HTTP clients and tries are gone.
- [ ] `webhooks` Webhooks move with their new inbox.
- [x] `socket` Open a socket with a signed request that ends with its sign-in.
- [x] `phone` The phone's core uses this client in place of its own.

## Left out

- One pause per account across calls. `slow_down` holds for the call that heard it.
- A clock without tokio. The client's own clock sleeps with tokio's timer; a phone that has none hands in its own `Clock`.
- Events and live documents keep their own connections until they move to this client's socket.

## Verification

- `scripts/architecture/cloud-address.test.mjs` for CLOUDCALL-010.
- State and model: [One call to Nessa Cloud](../../../docs/state/services/gateway/cloud-call.md), and [One socket to Nessa Cloud](../../../docs/state/services/gateway/cloud-socket.md), with controls that break each rule.
- Kani: `crates/nessa-cloud-client-core/src/*_proofs.rs` for CLOUDCALL-002, 003, 004 and 009.
- `crates/nessa-cloud-client/tests/client/`: the contract's vectors, every rule over the stand-in service, and the HTTP adapter over a real socket. `breaking.rs` runs every order of three failures, and ends the sign-in at every moment of two.
