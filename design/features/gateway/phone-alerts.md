# Feature: The alerts a phone asks for

## User intent

Saurav, 2026-12-28, on the iPhone app: "i want full support for nessa app". The
phone tells a person when a chat needs them, also while the app is closed. Apple
delivers that, so Nessa must know which phone wants what.

There are two primitives: what a device asked to be told of, kept with its
credential, and what is new for that device since the gateway last looked. The
gateway tells the second through Nessa Cloud, which hands it to Apple. Nessa
Cloud answers that it doesn't offer this until it has Apple's key, so nothing
goes out before the owner says so.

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
- **PHONEALERTS-007**: A phone is told only of what is new since the gateway last looked for it. The first look, after a start or after the phone asks for alerts, tells nothing. Each alert is decided on what holds just before it is sent: what the phone sees, what it asked for, and whether it is connected.
  Required scenarios: the-first-look-tells-nothing, what-newly-waits-is-told-once, what-is-offered-is-told-once, an-offer-list-that-can-not-be-read-tells-nothing, what-changes-during-a-send-holds-for-the-next
- **PHONEALERTS-008**: A phone that is connected is told nothing this way, since its own app tells it, and is not told later of what came while it was connected.
  Required scenarios: a-connected-phone-is-left-alone, a-phone-that-connects-during-a-send-is-told-no-more, a-phone-is-here-until-its-last-connection-ends
- **PHONEALERTS-009**: What a phone is told of is what its credential may read at that moment, by the same checks as a signed-in phone. Nothing is told for a credential that ended.
  Required scenarios: a-credential-that-ended-is-told-nothing, a-standing-session-is-refused-as-a-sign-in-is
- **PHONEALERTS-010**: That a chat finished or failed is told once, after it has not run or waited for two seconds, by how its last turn ended. A turn that ran and ended between two looks counts too. A turn a person stopped, or one that goes on by itself, is not told.
  Required scenarios: a-chat-that-rests-is-told-once, a-turn-no-look-saw-running-is-told, another-end-starts-the-rest-again, a-chat-that-goes-on-has-not-ended, how-the-last-turn-ended-is-told
- **PHONEALERTS-011**: An alert carries the phone's token, the kind, and the ids of the computer, the chat and the thing, and no text. What waits is named by its chat and then, for a review, its turn and permission, for a question or an agent's own ask, that word and its id: the phone names its own alert so, and shows one of the two. An id Nessa Cloud would not take is replaced by its fingerprint.
  Required scenarios: only-ids-go-out, an-id-that-is-not-plain-goes-as-its-fingerprint
- **PHONEALERTS-012**: An alert that could not be sent is tried again while it is still true, each time after a longer wait, and that phone is sent nothing else until then. A phone Apple no longer knows is forgotten, unless it gave a new token meanwhile. When Nessa Cloud doesn't offer alerts, or nobody is signed in to it, the alert is dropped.
  Required scenarios: what-was-not-sent-is-tried-again-while-true, a-phone-that-can-not-be-told-holds-up-no-other, a-phone-apple-does-not-know-is-forgotten, a-new-token-is-not-forgotten-for-an-old-one, what-is-not-offered-is-dropped

## Plan

`phone_alerts/` in `nessa-gateway-machines` answers `phoneAlerts.set` and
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

Each change reads and writes the file once, O(phones).

`phone_alerts/` in `nessa-gateway-machines` decides what is told. `Watched` holds
one phone's last look and compares it with the next, without a clock or a store of
its own. `Connected` counts each credential's open connections. `TellsPhones`
looks as soon as something changed, at most once a second and at least once a minute, through
two ports: what a phone sees, and who sends. It sends one alert, then reads everything again before
the next. A look costs O((phones + alerts sent) * open chats).

`composition/phone_alerts/` in `nessa-server` fills the ports. What a phone sees is
read for the session its credential would have if it signed in now
(`StandingSession`), from the open chats, what each of them waits on, and the offered
chats. A chat waits on a question or a review, of its agent or of one of Nessa's
own tools, as its own row says. The offered ones come from Nessa Cloud, so they are read again only after
something said they changed. It wakes on a committed record, a changed review and
a changed offer.

```mermaid
stateDiagram-v2
    [*] --> Seen: first look
    Seen --> New: waits, rests or is offered
    New --> Seen: the phone is connected
    New --> Seen: sent, not offered or not asked for
    New --> Held: could not be sent
    Held --> New: still true at the next try
    Held --> Seen: no longer true
```

A look during the wait after a failed send still counts what a connected phone saw.

Not covered:

- What happens while the gateway is not running is not told.
- A phone that loses its network without closing its connection counts as connected
  until the gateway notices.
- A connected phone doesn't make its own alert for a review of one of Nessa's own
  tools, since neither its list nor the announced reviews name those.
- When Nessa Cloud can't give the whole list of offered chats, no offer is told from it.

## Verification

- PHONEALERTS-001, 005 and 006: `crates/nessa-gateway-machines/tests/phone_alerts.rs`.
- PHONEALERTS-002 to 006: `crates/nessa-device-pairing/tests/alerts.rs`.
- PHONEALERTS-004, revoking: `crates/nessa-gateway-people/tests/credentials.rs` and
  `crates/nessa-server/tests/device_pairing/mounted.rs`; cancelling:
  `crates/nessa-server/tests/device_pairing/infrastructure/activation.rs`.
- PHONEALERTS-007 to 012: `crates/nessa-gateway-machines/tests/telling_phones.rs`.
- PHONEALERTS-009, the credential: `crates/nessa-auth-ports/src/application/session.rs`.
- PHONEALERTS-009, what a chat waits on: `crates/nessa-conversation/tests/conversation/app_calls.rs`.
- PHONEALERTS-010, the last turn: `crates/nessa-conversation/tests/conversation/`.
- PHONEALERTS-012, forgetting: `crates/nessa-device-pairing/tests/alerts.rs`.
