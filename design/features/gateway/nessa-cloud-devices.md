# Nessa Cloud device directory and account-introduced phones

## User intent

A person signed in to Nessa Cloud on a Mac and on an iPhone pairs them without
reading a code off one and typing it on the other (`#2111`). Signing in turns
native linking on, unless the person had turned it off (`#3207`). The Mac says
on the account’s device list where it is reached while it is signed in, native
linking is on and a relay is served. The phone finds the Mac there, dials it over the relay
and introduces itself, signed with its own key. The Mac checks on the account's
device list that the phone belongs to the account it is signed in to and records a Claimed pairing
for the exact key the phone proved over TLS. The Mac then shows the request in
Devices, and the phone is paired only after the person at the Mac approves it
with the existing `pairings.approve`.

The shapes are the devices part of the copied contract,
`crates/nessa-cloud-contract`. The decisions
are in [ADR 2111](../../../docs/adr/todo/2111-account-introduced-phone-pairing.md),
the ownership and state tables are in
[Nessa Cloud](../../../docs/design/nessa-cloud.md), and the
[state page](../../../docs/state/services/gateway/account-introduced-phone.md)
owns the chart. The desktop approval is
[introduced phone approval](../desktop/introduced-phone-approval.md) (NINTRO).

## Requirements

- **NDEV-008**: The short fingerprint of a device key matches the vectors.
  Required scenarios: fingerprint-of-device-key
- **NDEV-009**: A device’s name is at most as long as its row allows, holds no control characters and none that turn the text around, and always shows something: a name of only spaces or hidden characters is refused.
  Required scenarios: a-device-name-is-short-and-says-what-it-shows
- **NDEV-011**: The released defaults name each Nessa Cloud address once. They name no list of devices and no webhook service, because both answer at the service’s own address.
  Required scenarios: the-defaults-name-each-address-once
- **NDEV-014**: Every introduction refusal cause round-trips and the answer carries nothing else.
  Required scenarios: every-refusal-cause-round-trips-and-says-nothing-else
- **NDEV-015**: `PairingRecord::new_account_introduced` with the `Introduce` event moves from Available straight to Claimed for the TLS-proved key `D`, with one attempt whose input is the SHA-256 of the signed statement and whose actor is `Device(D)`.
  Required scenarios: an-introduction-claims-its-record-for-the-proved-key
- **NDEV-016**: Only an `OwnerPhoneReadWrite` intent can be introduced.
  Required scenarios: only-an-owner-phone-intent-is-introduced
- **NDEV-017**: An introduced record refuses Reserve and `OwnerPhoneApproved`, and `Introduce` is refused on a code record and on a record already claimed, so the kinds never mix.
  Required scenarios: an-introduced-record-refuses-code-and-signed-paths
- **NDEV-018**: Approval of an introduced record names exactly the introduced key, then the existing stage and activate make it Active.
  Required scenarios: approval-names-the-introduced-key-then-activates
- **NDEV-019**: A declined introduction ends Denied at the decision's time, keeping the owner as initiator.
  Required scenarios: a-declined-introduction-ends-denied-at-its-time
- **NDEV-020**: An unanswered introduction expires 900 seconds after creation and can no longer be approved.
  Required scenarios: an-unanswered-introduction-expires-and-cannot-be-approved
- **NDEV-021**: `admit_introduction` commits exactly one Claimed record for the gateway's single owner.
  Required scenarios: an-introduction-commits-one-claimed-record-for-the-owner
- **NDEV-022**: The same phone account key and the same `D` again is answered with the existing record and no new transition.
  Required scenarios: the-same-phone-and-key-is-answered-with-its-record
- **NDEV-023**: Another `D` for a phone that already has an open record is refused `busy`.
  Required scenarios: another-key-for-a-waiting-phone-is-busy
- **NDEV-024**: A fifth open introduced record is refused `busy` (cap 4).
  Required scenarios: more-than-the-open-cap-is-busy
- **NDEV-025**: A phone declined less than 10 minutes ago is refused `recentlyDeclined`; afterwards it can introduce itself again.
  Required scenarios: a-declined-phone-is-refused-for-ten-minutes
- **NDEV-026**: A gateway serving more than one person refuses introductions with `unavailable`.
  Required scenarios: a-gateway-serving-two-people-refuses-introductions
- **NDEV-027**: The registry ends an introduced record Expired when nobody answers it.
  Required scenarios: an-introduced-record-expires-unanswered
- **NDEV-028**: An approved introduction's owner-approved key is the introduced key.
  Required scenarios: an-approved-introduction-names-the-introduced-key
- **NDEV-029**: Restore refuses an introduced record whose marker was removed, whose history is empty, or whose `Introduce` was not made by the device; the unchanged file restores.
  Required scenarios: restore-refuses-an-introduced-marker-without-its-introduction
- **NDEV-030**: Only an open record (Available, Claimed, Approved, Staging) for the phone makes it busy; an Active record with another key does not.
  Required scenarios: only-an-open-record-for-the-phone-is-busy
- **NDEV-031**: A record past its expiry ends Expired, actor System, before the next introduction is decided.
  Required scenarios: a-lapsed-record-ends-expired-before-the-next-introduction
- **NDEV-032**: An introduction over native TLS claims the record for the key the TLS handshake proved, not a key named in the envelope.
  Required scenarios: an-introduction-on-native-tls-claims-for-the-proved-key
- **NDEV-033**: The same phone and key again over the native connection is answered with the record's status.
  Required scenarios: the-same-phone-and-key-again-is-answered-with-its-record
- **NDEV-034**: A refused introduction is answered with its cause and audited, and leaves no record.
  Required scenarios: a-refused-introduction-is-answered-and-audited-without-a-record
- **NDEV-035**: Before introductions are bound, or when the audit cannot be written, the answer is `unavailable`.
  Required scenarios: unbound-or-unaudited-introductions-are-unavailable
- **NDEV-036**: Approving the introduced key through the owner commands makes the phone Active through the existing activation.
  Required scenarios: approving-the-introduced-key-makes-the-phone-active
- **NDEV-037**: An introduction is served over a relay connection and refused over the tunnel, like every request except `OpenProduct`.
  Required scenarios: an-introduction-is-served-over-the-relay-but-not-the-tunnel
- **NDEV-038**: A denied introduction is announced on the introductions-changed signal and starts the cool-down.
  Required scenarios: a-denied-introduction-is-announced-and-cools-down
- **NDEV-042**: Introductions are audited `phone-introduced` or `phone-introduction-refused` with the cause, with the device `D` as initiator.
  Required scenarios: introductions-are-audited-with-the-device-as-initiator
- **NDEV-043**: When to say again where this computer is reached is a pure decision: for another sign-in, another name or another address at once, after a failure ten minutes later, and otherwise once a day. The number of what it says is always higher than the last one.
  Required scenarios: when-to-tell-again-and-with-which-number
- **NDEV-044**: Signed out, the directory sends nothing.
  Required scenarios: signed-out-the-directory-sends-nothing
- **NDEV-045**: A signed-in computer writes its name and where it is reached, signed with its own key, into the account’s one list of devices. It writes again only when the list says something else, or something it did not sign.
  Required scenarios: a-signed-in-computer-says-once-where-it-is-reached, a-listing-this-computer-did-not-sign-is-said-again
- **NDEV-046**: When its row changed meanwhile, the row is read again and written once more.
  Required scenarios: a-listing-changed-meanwhile-is-read-again
- **NDEV-047**: With linking off or no relay the list doesn’t say where this computer is reached, and the status says why. The computer stays on the list, because it is signed in.
  Required scenarios: without-linking-or-a-relay-it-is-not-reached-and-says-why
- **NDEV-048**: The list is the list of sign-ins, so the end of the sign-in ends the listing too.
  Required scenarios: signing-out-takes-the-listing-with-it
- **NDEV-050**: A failed listing is audited `directory-list-failed`, reported `failed`, and retried after 10 minutes.
  Required scenarios: a-failed-listing-is-recorded-and-tried-again-after-ten-minutes
- **NDEV-051**: A listing whose `directory-listed` audit fails is reported `failed` and recorded at the next try.
  Required scenarios: a-listing-nobody-recorded-is-recorded-later
- **NDEV-053**: End to end over real native TLS, a phone of the signed-in account introduces itself, the owner hears `pairings.waitingChanged`, approves it with `pairings.approve`, and the phone becomes Active; the audit file records `phone-introduced`.
  Required scenarios: an-account-phone-introduces-itself-and-the-owner-approves-it
- **NDEV-054**: End to end, a phone of another account is refused `notThisAccount`; a reader session hears no `pairings.waitingChanged` and the owner hears exactly the open introductions.
  Required scenarios: another-account-is-refused-and-only-an-owner-hears-of-waiting-phones
- **NDEV-055**: `cloud.getStatus` names the directory listing state only while connected.
  Required scenarios: nessa-cloud-status-names-the-directory-listing-when-connected
- **NDEV-056**: An introduction whose `phone-introduced` audit cannot be written commits no record; once the audit is available again the same introduction commits and is audited.
  Required scenarios: an-introduction-whose-evidence-fails-commits-nothing
- **NDEV-057**: The `pairings.waitingChanged` forwarder reads again after a passing failure and goes on sending snapshots; it stops only when the session is refused or the connection closes.
  Required scenarios: a-transient-read-failure-is-retried-and-the-stream-goes-on, a-permission-refusal-stops-the-stream, a-closed-connection-stops-the-stream
- **NDEV-058**: `phone-introduced` carries the short fingerprint of the device key the owner compares, not the phone's account key.
  Required scenarios: introductions-are-audited-with-the-device-as-initiator
- **NDEV-059**: Two identical asks from the same phone and key at once are both answered with the one record that commits; neither is answered `unavailable` or audited as refused.
  Required scenarios: two-identical-asks-at-once-share-one-record
- **NDEV-060**: A failed `pairings.waitingChanged` read is retried when it can pass (a busy or stale registry, an owner authorization that could not be evaluated, or an admission answered `busy`) and stops the stream on a standing refusal (a refused, revoked, expired or mismatched session, or a gateway shutting down).
  Required scenarios: a-passing-store-or-policy-failure-is-retried, a-standing-refusal-stops, an-admission-that-could-not-be-verified-is-retried, a-refused-admission-stops
- **NDEV-061**: Failed `pairings.waitingChanged` reads in a row wait 1, 2, 4, 8 and 16 seconds, then 30 seconds each; a good read starts again from one second.
  Required scenarios: failures-in-a-row-wait-longer-up-to-the-cap, a-good-read-starts-the-wait-again-from-one-second
- **NDEV-062**: When the session store, the browser-session store or Cedar cannot answer now, request admission answers `busy`, or a live connection whose standing cannot be rechecked closes `temporary_unavailable` to retry, so a window or a phone's pairing stream waits and asks again; a refused credential is still answered `not_signed_in`.
  Required scenarios: a-store-outage-is-answered-as-a-wait, a-policy-outage-is-answered-as-a-wait, a-browser-session-store-outage-is-answered-as-a-wait, a-phone-check-that-could-not-be-verified-stays-a-wait-in-record-reads, a-refused-credential-is-answered-unauthorized, the-window-stays-signed-in-through-a-store-outage
- **NDEV-063**: One classifier, `AccessError::refusal`, splits every access error into one that passes (the authority could not answer now) and one that stands; every admission code and connection close reason follows it.
  Required scenarios: the-classifier-splits-every-access-error, every-admission-code-comes-from-the-one-classifier

- **NDEV-064**: A phone signed in to Nessa Cloud introduces itself with its account, device and sign-in, signed with its device key over the computer's native key, the key its TLS proved, the attempt, the time, its name and its platform. It sends no token, and no other introduction is a request.
  Required scenarios: the-statement-binds-each-of-its-parts, the-statements-bytes-stay-the-same, a-phone-introduces-itself-without-its-token, an-introduction-longer-than-an-envelope-is-not-sent, an-introduction-by-token-is-not-a-request

- **NDEV-065**: The computer checks such an introduction against the device list of its own sign-in, read from Nessa Cloud for each introduction and never from a kept copy. A phone that names another account is refused before anything is read, and the list is read once at a time with two seconds between reads, so that strangers can't use up the person's own limit. It accepts a phone that is on that list now, with that sign-in, whose listed key signed the statement within 300 s of the time at Nessa Cloud (NDEV-066). The record names the phone by that key.
  Required scenarios: a-phone-on-the-list-is-verified, the-list-is-read-for-each-introduction, strangers-cannot-cause-many-reads

- **NDEV-066**: A phone of another account, one that isn't on the list, or a later or earlier sign-in of the same phone is refused `notThisAccount`, and so is every phone when the computer is signed out. A statement for another computer, key or attempt, one signed by another key, a computer's row and a time more than 5 minutes off are `invalid`. The time is Nessa Cloud's, and is taken after the list was read, because that answer tells a computer whose own clock is wrong. So such a computer still lets phones in. When the list can't be read, or the computer signs in again meanwhile, the answer is `unavailable`.
  Required scenarios: a-phone-that-is-not-on-the-list-is-refused, a-changed-or-replayed-introduction-is-invalid, the-time-is-the-services-and-not-this-computers, a-computer-with-a-wrong-clock-lets-a-phone-in, a-list-that-cannot-be-read-is-unavailable

- **NDEV-067**: End to end over real native TLS, a phone on the list introduces itself, the owner approves it, and it becomes Active. After it is removed from the list a new introduction is refused.
  Required scenarios: a-listed-phone-is-approved-by-the-owner, a-removed-phone-is-refused

- **NDEV-068**: `cloudDevices.list` answers with the one list of what is signed in to the account, in the order the devices signed in, and says which one is this computer. When Nessa Cloud can't be read, the answer is a refusal and never half of the list.
  Required scenarios: settings-shows-the-one-list

- **NDEV-069**: Removing a device ends the sign-in it has on the list now, for good. It is on record before it is sent and after it ended. A device that is gone already is a success, and the record says it wasn't signed in. The device that asks can't remove itself this way. When the answer is lost, or the end can't be recorded, the caller hears that it may have been made and the record says no more than what is known. Asking again finds out.
  Required scenarios: removing-a-device-ends-its-sign-in-and-is-on-record, a-removal-nobody-can-record-is-not-done, a-removal-without-an-answer-is-on-record-and-can-be-asked-again, a-removal-whose-end-nobody-could-record-is-never-told-as-not-made

- **NDEV-070**: The app signs a device out with `cloudDevices.signOut`, which asks for nothing else. The device is signed out for good and can sign in again only as a person does. This computer signs itself out as everywhere else, and is refused here.
  Required scenarios: a-device-is-signed-out-from-settings, stand-in-own-device, window-signs-out

- **NDEV-071**: Only the person who is signed in to Nessa Cloud here signs a device out. A refusal is on record.
  Required scenarios: a-colleague-signs-no-device-out-and-that-is-on-record

- **NDEV-072**: A name from the list is cut to what the app takes, without letters that can't be seen or that turn the text around. One device's name never keeps the others from being listed.
  Required scenarios: a-name-from-the-list-always-fits-and-hides-nothing

- **NDEV-073**: When the computer's sign-in ends (signing out, an end by Nessa Cloud, or another sign-in in its place), every introduction the owner has not answered ends `SignedOut`, by `System`, after this computer stopped checking phones with it and before the sign-in is gone from it, and `pairings.waitingChanged` no longer holds it. One past its deadline keeps `Expired`. It starts no cool-down. The phone hears `cancelled`, which says nothing about the sign-in.
  Required scenarios: only-a-waiting-introduction-ends-with-the-sign-in, signing-out-ends-what-the-owner-has-not-answered, every-end-of-a-sign-in-ends-what-waits-after-checks-have-stopped

- **NDEV-074**: An introduction that was checked while the sign-in was still there, and is recorded after it ended, ends `SignedOut` too.
  Required scenarios: a-phone-checked-before-the-sign-in-ended-is-not-left-waiting

- **NDEV-075**: The end of the sign-in leaves an approved or linked phone, and a pairing by code, as they are.
  Required scenarios: the-end-of-a-sign-in-leaves-an-allowed-phone-and-a-code-alone

- **NDEV-076**: Turning linking on starts it in the running gateway, which keeps serving, so the vault stays unlocked. `pairings.setLinking` answers `started`, and the device list is told at once. For that, a gateway for one person prepares its linking key and stores while linking is off, and keeps no address open. A gateway that keeps its records in a shared database, so that a replica can take over, prepares nothing: a frozen leader would still hold that key when the next one takes the lead (LEAD-002). There, turning linking on restarts the gateway. A start that comes before the gateway is composed waits for it, and none begins once the gateway is closing. The gateway restarts instead when the saved settings name another address or a tunnel, when the start fails, and for every other change to linking. The record names what happened, a start or a restart.
  Required scenarios: linking-turned-on-starts-in-the-running-gateway, linking-starts-on-any-free-port-too, a-start-waits-until-the-gateway-is-composed, an-address-changed-in-the-file-meanwhile-restarts, a-gateway-that-is-closing-restarts-instead-of-starting, linking-started-later-is-told-without-another-reason, while-linking-is-off-nothing-is-linked, while-linking-is-off-no-address-is-open, state-only-linking-needs-does-not-stop-a-gateway-with-linking-off

- **NDEV-077**: While the computer is signed in to Nessa Cloud and nobody has turned linking on or off here, the gateway turns it on, by the sign-in and without a question. The record says so. A choice that a person made is left as it is, also linking turned off before the sign-in, and signed out nothing is turned on, also when the sign-out comes while linking is being turned on. A gateway that keeps its records in a shared database is left as it is, because turning linking on there needs a restart. The sign-in never restarts the gateway. One that could not turn linking on is tried again ten minutes later. When the start itself fails, or its outcome cannot be recorded, the setting is taken back, and the next start of the gateway asks again.
  Required scenarios: a-signed-in-computer-turns-linking-on-and-is-reached-at-once, signed-out-nothing-turns-linking-on, linking-that-could-not-be-turned-on-is-asked-again-later, the-sign-in-leaves-a-choice-the-person-made, the-sign-in-turns-on-linking-nobody-chose, a-start-whose-outcome-is-not-recorded-still-serves, the-sign-in-takes-back-a-start-that-failed, a-change-by-the-sign-in-names-no-caller, linking-turned-off-before-the-sign-in-stays-off, a-sign-out-meanwhile-leaves-linking-off, a-sign-out-after-the-setting-is-written-takes-it-back

- **NDEV-078**: The owner may choose `always` for the account's devices. Then a phone that introduced itself is approved for its proved key as soon as an owner's window or phone is connected, by the existing approval, with that owner's session and Cedar's answer, and never by the gateway itself. That it was the choice is recorded first, with the owner and the phone; a phone whose record or approval fails keeps waiting and asks as before. One that was approved and whose activation stops is finished or cancelled in Settings › Devices, as after a pressed Allow. With `ask`, the default, nothing is approved without a person. The choice is looked at again before each phone and once more right before its approval is committed.
  Required scenarios: with-always-an-account-phone-is-allowed-in-the-owners-name, an-allowance-that-cannot-be-recorded-still-asks, ask-saved-while-a-phone-is-being-allowed-holds-for-every-phone

- **NDEV-079**: `pairings.setAccountDevices` saves the choice in `config.json` `native.accountDevices`, records it with the request id the caller gave, and the running gateway follows it at once, also for phones that already wait. The choice is kept when linking is turned off. It is refused while `config.json` holds no choice about linking, and so is a request id the schema does not take. `always` holds only once its outcome is recorded, and is taken back from `config.json` when it can't be; `ask` holds as soon as it is saved. Phones that are linked stay linked.
  Required scenarios: the-choice-for-the-accounts-devices-is-saved-and-followed-at-once, the-choice-outlives-linking-turned-off, always-is-refused-before-linking-was-ever-on, an-unrecorded-choice-allows-nobody, the-choice-for-the-accounts-devices-looks-at-who-waits-again, the-choices-record-names-its-request, a-choice-carries-its-request-id

- **NDEV-080**: Each refusal of `cloudDevices.list` and `cloudDevices.signOut` has its own code, and the window tells each in its own words.
  Required scenarios: window-refusals

- **NDEV-081**: A device's name comes from the account's one list. Where a name is only a help, a list that is slow, down or silent holds the answer up for 3 seconds at most, and the device is then shown by the end of its id.
  Required scenarios: names-never-hold-up-an-answer-and-are-asked-for-sparingly, a-device-is-named-as-the-accounts-list-names-it

- **NDEV-082**: The list is answered in pages of 50, and reading them all gives each device once.
  Required scenarios: window-every-page

- **NDEV-083**: When another device signs in to the account after this one did, a window on this computer says so once: its name, and "Not you? Sign it out." The button leads to the devices of the account. Each device is told once, also over a restart of the app, and a notice that was closed stays closed. The window looks when it is opened or returned to and every 5 minutes, on its own gateway. Devices that were there before this computer signed in are not told. A sign-out in any list of this window is read again by all of them, so a notice never offers a device that was just signed out.
  Required scenarios: newer-than-here, each-told-once, nothing-new, notice-signs-out, notice-closed, own-computer, every-list-hears, through-the-gateway

- **NDEV-084**: The devices of the account are listed with this computer first, and each other one can be signed out after one question. Only the pressed one is signed out, a lost answer is said as unknown until the list is read again, and devices of the same name are told apart by the end of their id.
  Required scenarios: every-order, never-stuck, same-names

## Plan

- [x] `protocol` Freeze the introduction envelope, `pairings.waitingChanged` and the directory status (NDEV-008 to NDEV-014).
- [x] `auth` Add the account-introduced record kind, `admit_introduction` and the registry's `IntroductionStore` (NDEV-015 to NDEV-031).
- [x] `device-pairing` Admit an introduction as a first envelope on native TLS, audit it and announce introductions changed (NDEV-032 to NDEV-038).
- [x] `gateway` Add the Cloud phone verifier and audit, `NessaCloudDirectory` over [the one client](cloud-client.md), `pairings.waitingChanged` and the directory status (NDEV-042 to NDEV-051, NDEV-055).
- [x] `server` Compose the directory and bind introductions when native pairing is composed (NDEV-053, NDEV-054).
- [x] `model` Model racing introductions and the `pairings.waitingChanged` forwarder, with negative controls (`AccountIntroducedPhone.tla`, `PairingWaiting.tla`; #2159).
- [x] `follow-ups` Answer a racing identical ask with its record, retry policy errors in `pairings.waitingChanged` with a growing wait (NDEV-059 to NDEV-061; #2159).
- [x] `admission` Answer a store or Cedar outage `busy` at every admission, through one classifier of access errors (NDEV-062, NDEV-063; `AdmissionAnswers.tla`; #2295).
- [x] `sign-in` Check a phone's introduction against the device list in place of its token (NDEV-064 to NDEV-067).
- [x] `own-list` The check uses the computer's own sign-in, by [the one client](cloud-client.md).
- [x] `one-list` Settings reads and removes from the one list (NDEV-068 to NDEV-072).
- [x] `one-introduction` Remove the introduction by token, its token and signature code, and the signed gateway and phone records of the older device directory.
- [x] `sign-out` End what waits for the owner with the sign-in it was asked under (NDEV-073 to NDEV-075; `IntroducedPhoneSignOut.tla`; #2159).
- [x] `linking-with-sign-in` Turn linking on with the sign-in, in the running gateway (NDEV-076, NDEV-077; #3207).
- [x] `account-devices` Let the owner allow every device of the account (NDEV-078, NDEV-079; #3207).
- [x] `new-sign-in` Tell of a device that signs in, with a way to sign it out (NDEV-080 to NDEV-084).

## Verification

- Protocol: `crates/nessa-protocol/tests/nessa_cloud.rs` and `tests/pairing/wire/introduction.rs`.
- Auth: `crates/nessa-auth/tests/domain/pairing/introduction.rs` and `src/adapters/local/registry/pairing/introductions_tests.rs`.
- Native connection: `crates/nessa-server/tests/device_pairing/infrastructure/{introduction,listener}.rs`.
- Gateway: `crates/nessa-gateway-cloud/tests/nessa_cloud/{device_introduction,directory}.rs`, `tests/methods/computer/devices.rs`, `crates/nessa-gateway/tests/product/socket/vault.rs`, `src/product/pairing_waiting.rs` (NDEV-057, NDEV-061) and `src/product/pairing.rs` (NDEV-060), `src/product/socket.rs` (NDEV-062, NDEV-063); auth: `src/application/ports.rs` (NDEV-063).
- Models: [`AccountIntroducedPhone.tla`](../../../docs/state/tla/services/gateway/AccountIntroducedPhone.tla) and [`PairingWaiting.tla`](../../../docs/state/tla/services/gateway/PairingWaiting.tla) and [`AdmissionAnswers.tla`](../../../docs/state/tla/services/gateway/AdmissionAnswers.tla), with their negative controls in `scripts/state-docs/probes/account-introduced-phone.mjs` and `admission-answers.mjs`.
- Linking with the sign-in: `crates/nessa-server/tests/composition/native_pairing.rs`, `crates/nessa-gateway-cloud/tests/nessa_cloud/directory.rs`, `crates/nessa-gateway-machines/tests/{linking_devices,peers}.rs` and `crates/nessa-device-pairing/src/infrastructure/linking_audit.rs` (NDEV-076, NDEV-077).
- The choice for the account's devices: `crates/nessa-server/tests/device_pairing/account_introduction.rs` (NDEV-078), `crates/nessa-server/src/composition/native_linking.rs` and `crates/nessa-gateway-machines/tests/linking_devices.rs` (NDEV-079).
- The window: `src/desktop/cloud-devices/` and `src/desktop/cloud/adapters/{gateway,in-memory}/` (NDEV-070, NDEV-080, NDEV-082 to NDEV-084), and through a real gateway `verification/eval/desktop/stories/cloud-devices-sign-out.ts` (NDEV-083) and `cloud-device-removed.ts`.
- End to end: `crates/nessa-server/tests/device_pairing/{account_introduction,device_introduction}.rs`.
