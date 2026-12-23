# 2111. Phones signed in to the owner's Nessa Cloud account introduce themselves to the owner's Macs

## Purpose

A person signed in to Nessa Cloud on a Mac and on an iPhone should not have to
read a pairing code off one and type it on the other. The phone finds the Mac
through a small account device directory and asks it to pair; the Mac shows the
request in Devices and pairs only after the person at the Mac allows it.

- **Date:** 2026-12-10
- **Status:** proposed
- **Issue:** [#2111](https://github.com/nessalabs/nessa-agent/issues/2111)
- **Contract:** `nessa-cloud/docs/device-directory-spec.md` (v1), sections 0–2, 5 and 7–11.

## Context

Code pairing ([ADR 811, pairing by code](811-owner-phone-authorization.md#pairing-by-code))
already does every step except the code: the phone's per-Mac key `D` is proven
by mutual raw-public-key TLS, the owner approves the exact claimed key with
`pairing.approve`, the phone polls `Status` over pinned TLS, and relay
connections may pair. What the code adds is that the phone proves it is talking
to the real gateway and that the gateway knows which device to show. An account
introduction replaces the code with two facts both ends can check:

- the phone holds an issuer-signed `phoneToken` for account `U` and the phone
  account key `A_p` it names, and signs the introduction with `A_p`, binding the
  Mac's native key `K` and the TLS key `D`;
- the Mac is signed in to account `U` (its stored Nessa Cloud connection).

A phone that signs in with its own device token holds no `phoneToken`. Its first
fact is its row on the account's device list, which the Mac reads for each
introduction, and it signs with the key that row names
([NDEV-064 to NDEV-067](../../../design/features/gateway/nessa-cloud-devices.md)).
The rest of this decision is the same for both, with the signed statement in the
place of the token.

The directory only helps the phone find `K` and the relay. It never grants.

## Decision

1. **Contract owner.** `nessa_protocol::nessa_cloud` owns the defaults file,
   the issuer token wire structs and their verification, the canonical record,
   request and introduction bytes, and the fingerprint. The vectors in
   `protocol/fixtures/nessa-cloud-devices-vectors.json` are frozen and copied to
   the Worker. `nessa-auth`'s `adapters::pairing::tls` owns the native record
   cross-signature, beside the other contexts `NativeIdentity` signs.
2. **An introduction is a pairing record that starts Claimed.**
   `PairingRecord::new_account_introduced` is an `OwnerPhoneReadWrite`
   invitation whose one event `Introduce(attempt, D, introduction)` moves it
   from Available straight to Claimed with one attempt whose outcome is
   `Claimed`. It refuses Reserve, Begin and `OwnerPhoneApproved`. From Claimed
   it reuses approve, deny, stage, activate, status and Cedar unchanged, so
   `owner_approved_key` is `D` only after `pairing.approve`.
   The attempt's input is the SHA-256 of the phone's issuer token
   (`IntroductionMessage::token_digest`), so the record names the exact token
   it was admitted with without storing it.
3. **Checking the account is identity proof; capping is capacity.** Both stay
   in Rust (CODING_STANDARDS, "What is not policy"). No Cedar bundle changes.
   An owner-phone purpose session is refused `pairing.pending`,
   `pairing.approve` and `pairing.deny` by the existing default deny.
4. **One approval authority.** The desktop uses the existing `pairing.pending`,
   `pairing.approve` and `pairing.deny`. The new `pairing.waiting` event is a
   snapshot of the same records, pushed when introductions change.
5. **The directory listing is the Mac's.** `NessaCloudDirectory` lists the Mac
   while it is signed in, native linking is on and a relay is served, and
   removes it before the vault forgets the connection on sign-out. Signed out,
   it makes no requests.
6. **The gateway is the registry's single owner.** A gateway with more than one
   person refuses introductions with `unavailable`.

## Lifecycle

The record lifecycle after `Introduce` is the existing pairing lifecycle. This
table adds the introduction events and the orderings that can reach the same
record. Each row is at least one test.

| From | Event | Who | Result | Evidence |
| --- | --- | --- | --- | --- |
| no record for `(A_p, D)` | verified introduction | device `D` | Claimed, expiry created + 900 s, phone answered `Claimed` | `PairingTransition` before Available, after Claimed, event `Introduce`, actor `Device(D)`; audit `PhoneIntroduced` |
| Claimed for `(A_p, D)` | the same introduction again (any attempt) | device `D` | the same record, no new transition | none; status read |
| Claimed for `(A_p, D')`, `D' != D` | introduction with `D` | device `D` | refused `busy` | audit `PhoneIntroductionRefused{busy}` |
| 4 non-terminal introduced records | another introduction | device | refused `busy` | audit |
| Terminal `Denied` within 10 minutes for `A_p` | introduction | device | refused `recentlyDeclined` | audit |
| any | token from another account, Mac signed out, or another issuer | device | refused `notThisAccount`; no record | audit |
| any | vault locked | device | refused `unavailable`; no record | audit |
| any | more than one person on the gateway | device | refused `unavailable`; no record | audit |
| Claimed | `pairing.approve(invitation, D)` | owner | Approved, then the existing stage and activate | existing `Approve` evidence |
| Claimed | `pairing.approve(invitation, other key)` | owner | refused `Conflict`, record unchanged | existing |
| Claimed | `pairing.deny` | owner | Terminal `Denied`; starts the 10 minute cool-down | existing `End(Denied)` |
| Claimed | expiry passes | system | Terminal `Expired` | existing `End(Expired)` |
| Terminal `Expired` | `pairing.approve` | owner | refused `Expired`; the dialog shows "This request expired" | existing |
| Approved or later | introduction for the same `(A_p, D)` | device | the record's current status | none |
| Active for `(A_p, D')`, `D' != D` | introduction with `D` | device `D` | a new Claimed record; only an open record (Available, Claimed, Approved, Staging) for `A_p` is `busy` | as the first row |
| Terminal `Denied` 10 minutes or more ago, or `Expired`, for `A_p` | introduction | device | a new Claimed record | as the first row |
| Claimed past its expiry | any introduction | device | the record ends `Expired` first, then the introduction is decided against what remains | existing `End(Expired)`, actor `System` |
| any | introduction over a tunnel connection | device | refused at the connection, like every request except `OpenProduct` | none |

Introductions change: `pairing.waiting` is pushed after each committed
introduce, approve, deny, cancel or expiry of an introduced record. A desktop
that misses an event still sees the record on its next `pairing.pending` poll.

## Alternatives considered

- **A new approval method for introductions.** It would be a second authority
  over the same record; the existing methods already approve an exact key.
- **Adding a field to the Mac's callback bundle.** Released Macs parse it with
  `deny_unknown_fields`; the admission token already attests `A_m`.
- **Granting on account match alone.** Any phone holding a token for the
  account could then pair; the person at the Mac must still allow it.

## Consequences

- The defaults file gains `devicesUrl`. The Worker runs on `workers.dev`
  because `nessalabs.ai` is on Vercel DNS; the owner confirms the exact
  subdomain before release and changes it in `protocol/defaults/nessa-cloud.json`
  only.
- A phone with no user-assigned device name is shown as "iPhone".
- The native client dials relay-only when a directory record names no direct
  address.
