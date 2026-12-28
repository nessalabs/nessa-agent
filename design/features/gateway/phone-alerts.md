# Feature: The alerts a phone asks for

## User intent

Saurav, 2026-12-28, on the iPhone app: "i want full support for nessa app". The
phone tells a person when a chat needs them, also while the app is closed. Apple
delivers that, so Nessa must know which phone wants what.

The primitive is what a device asked to be told of, kept with its credential.
This part only keeps it. Sending goes through Nessa Cloud and Apple and starts
only with the owner's yes.

## Requirements

- **PHONEALERTS-001**: The owner's paired phone asks for itself only. Anyone else is refused, also another device paired only to read, and nothing is kept.
  Required scenarios: a-phone-asks-for-itself, who-is-not-a-paired-phone
- **PHONEALERTS-002**: Setting replaces what the phone asked for before. The same values again change nothing and record nothing, since a phone sets them on every connection.
  Required scenarios: set-replaces-and-the-same-again-does-nothing
- **PHONEALERTS-003**: One phone is kept once. When it is paired again and sets its alerts, what it asked for under its earlier credential goes.
  Required scenarios: one-phone-is-kept-once
- **PHONEALERTS-004**: What a phone asked for goes when it says so, when its credential is revoked and when its pairing is cancelled, also while device linking is off or while it is asking.
  Required scenarios: forgotten-when-asked-or-revoked, revoking-forgets-all-that-is-kept, cancelling-a-paired-phone-forgets-its-alerts, a-phone-that-changes-while-it-asks, a-withdrawn-phone-goes-when-nothing-can-be-recorded
- **PHONEALERTS-005**: Each change is recorded before it is made, and again with how it ended, with the phone, before and after, cause and who asked, and never with the token. A change a phone asks for that can't be recorded is not made. One that follows from a withdrawn credential is made all the same, and what could not be recorded then is recorded with the next change or when the same is asked again. An answer says when a change may have been made.
  Required scenarios: a-change-is-recorded-without-the-token, what-can-not-be-recorded-or-kept-is-not-changed, a-change-that-was-not-written-is-recorded-so, a-change-that-was-not-made-says-so, a-revoked-phone-that-can-not-be-forgotten
- **PHONEALERTS-006**: Only a whole token of hexadecimal digits is taken, and only a request id of 1 to 256 bytes.
  Required scenarios: only-a-whole-token-is-taken, a-request-id-is-bounded, what-is-no-token-is-refused, a-token-is-as-long-as-the-contract-says

## Plan

`phone_alerts.rs` in `nessa-gateway-machines` answers `phoneAlerts.set` and
`phoneAlerts.remove`. Whether the caller is the owner's paired
phone is asked of `CredentialDeviceSource`, which knows what each credential was
issued to. The grant is `sessions.read`: an alert
says that something happened in a chat, so whoever may read chats may be told.

`alerts/` in `nessa-device-pairing` keeps them, in one private file beside the
gateway's state, and writes the record. `credentials.revoke` forgets everything
kept for a credential through `KeptForCredential`, which the device tunnel's secret
already used; `pairings.cancel` forgets both in the pairing runtime. A phone that
was revoked while its request was being written is looked up once more after, in
the credentials' own store, and forgotten. When that can't be read, what was
written stays and the answer says it may have been.

An alert will carry the computer, the chat and the kind, and no text of the chat.
Whoever sends them must read what is kept and check that the credential still
stands.

Each change reads and writes the file once, O(phones).

## Verification

- PHONEALERTS-001, 005 and 006: `crates/nessa-gateway-machines/tests/phone_alerts.rs`.
- PHONEALERTS-002 to 006: `crates/nessa-device-pairing/tests/alerts.rs`.
- PHONEALERTS-004, revoking: `crates/nessa-gateway-people/tests/credentials.rs` and
  `crates/nessa-server/tests/device_pairing/mounted.rs`; cancelling:
  `crates/nessa-server/tests/device_pairing/infrastructure/activation.rs`.
