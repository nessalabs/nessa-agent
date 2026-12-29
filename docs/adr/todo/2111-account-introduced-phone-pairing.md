# 2111. Phones signed in to the owner's Nessa Cloud account introduce themselves to the owner's Macs

## Purpose

A person signed in to Nessa Cloud on a Mac and on an iPhone should not have to
read a pairing code off one and type it on the other. The phone finds the Mac
through a small account device directory and asks it to pair; the Mac shows the
request in Devices and pairs only after the person at the Mac allows it.

- **Date:** 2026-12-10
- **Status:** proposed
- **Issue:** [#2111](https://github.com/nessalabs/nessa-agent/issues/2111)
- **Contract:** the devices part of `crates/nessa-cloud-contract`.

## Context

Code pairing ([ADR 811, pairing by code](811-owner-phone-authorization.md#pairing-by-code))
already does every step except the code: the phone's per-Mac key `D` is proven
by mutual raw-public-key TLS, the owner approves the exact claimed key with
`pairing.approve`, the phone polls `Status` over pinned TLS, and relay
connections may pair. What the code adds is that the phone proves it is talking
to the real gateway and that the gateway knows which device to show. An account
introduction replaces the code with two facts both ends can check:

- the phone is on account `U`'s device list, which the Mac reads for each
  introduction, and signs the introduction with the key `A_p` that its row names,
  binding the Mac's native key `K` and the TLS key `D`;
- the Mac is signed in to account `U` (its stored Nessa Cloud connection).

Amended 2026-12-23: the phone first proved its account with an issuer-signed
token. Its row on the list took the place of that token, and the introduction by
token is removed
([NDEV-064 to NDEV-067](../../../design/features/gateway/nessa-cloud-devices.md)).

Amended 2026-12-29: signing in to Nessa Cloud turns native linking on, unless the
person at the Mac had chosen for themselves
([NDEV-076 and NDEV-077](../../../design/features/gateway/nessa-cloud-devices.md),
[#3207](https://github.com/nessalabs/nessa-agent/issues/3207)). Before, a person
signed in on both devices still had to find the switch, and turning it on
restarted the gateway, which locked the vault that holds the sign-in.

The directory only helps the phone find `K` and the relay. It never grants.

## Decision

1. **Contract owner.** `nessa_protocol::nessa_cloud` owns the defaults file, the
   rule for a device's name and the fingerprint; the copied contract
   (`nessa-cloud-contract`) owns the shapes and the signed statement's bytes.
2. **An introduction is a pairing record that starts Claimed.**
   `PairingRecord::new_account_introduced` is an `OwnerPhoneReadWrite`
   invitation whose one event `Introduce(attempt, D, introduction)` moves it
   from Available straight to Claimed with one attempt whose outcome is
   `Claimed`. It refuses Reserve, Begin and `OwnerPhoneApproved`. From Claimed
   it reuses approve, deny, stage, activate, status and Cedar unchanged, so
   `owner_approved_key` is `D` only after `pairing.approve`.
   The attempt's input is the SHA-256 of the signed statement, so the record
   names the exact statement it was admitted with without storing it.
3. **Checking the account is identity proof; capping is capacity.** Both stay
   in Rust (CODING_STANDARDS, "What is not policy"). No Cedar bundle changes.
   A phone that is already paired may answer it as the owner
   ([#3101](https://github.com/nessalabs/nessa-agent/issues/3101)).
4. **One approval authority.** The desktop uses the existing `pairing.pending`,
   `pairing.approve` and `pairing.deny`. The new `pairing.waiting` event is a
   snapshot of the same records, pushed when introductions change. With
   `always`, building that snapshot for a connected owner first approves what
   waits, through the same `pairing.approve` and with that owner's session.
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
| any | another account, a phone that isn't on the list, or the Mac signed out | device | refused `notThisAccount`; no record | audit |
| any | vault locked | device | refused `unavailable`; no record | audit |
| any | more than one person on the gateway | device | refused `unavailable`; no record | audit |
| Claimed | `pairing.approve(invitation, D)` | owner | Approved, then the existing stage and activate | existing `Approve` evidence |
| Claimed | `pairing.approve(invitation, other key)` | owner | refused `Conflict`, record unchanged | existing |
| Claimed | `pairing.deny` | owner | Terminal `Denied`; starts the 10 minute cool-down | existing `End(Denied)` |
| Claimed | expiry passes | system | Terminal `Expired` | existing `End(Expired)` |
| Claimed | the Mac's Nessa Cloud sign-in ends | system | Terminal `SignedOut`, no cool-down; the phone is told `cancelled` | `End(SignedOut)` |
| Claimed after the sign-in ended (the check ran before) | the commit | system | Terminal `SignedOut` at once | `End(SignedOut)` |
| Approved or later, or a pairing by code | the Mac's Nessa Cloud sign-in ends | system | unchanged | none |
| Terminal `Expired` | `pairing.approve` | owner | refused `Expired`; the dialog shows "This request expired" | existing |
| Approved or later | introduction for the same `(A_p, D)` | device | the record's current status | none |
| Active for `(A_p, D')`, `D' != D` | introduction with `D` | device `D` | a new Claimed record; only an open record (Available, Claimed, Approved, Staging) for `A_p` is `busy` | as the first row |
| Terminal `Denied` 10 minutes or more ago, or `Expired`, for `A_p` | introduction | device | a new Claimed record | as the first row |
| Claimed past its expiry | any introduction | device | the record ends `Expired` first, then the introduction is decided against what remains | existing `End(Expired)`, actor `System` |
| any | introduction over a tunnel connection | device | refused at the connection, like every request except `OpenProduct` | none |

Introductions change: `pairing.waiting` is pushed after each committed
introduce, approve, deny, cancel, expiry or end by sign-out of an introduced
record, and once on every new connection. A desktop that was not connected
therefore hears the records that wait as soon as it is again; it does not poll
for them.

## Alternatives considered

- **A new approval method for introductions.** It would be a second authority
  over the same record; the existing methods already approve an exact key.
- **Granting on account match alone, as the default.** Any phone signed in to
  the account could then pair, so the person at the Mac allows each one. An
  owner may choose otherwise ([#3207](https://github.com/nessalabs/nessa-agent/issues/3207)):
  with `native.accountDevices` set to `always`, the account match is enough.
  Whoever gets into the account then also gets into this Mac.

## Consequences

- The defaults file names no list of devices: it answers at the service's own
  address.
- A phone with no user-assigned device name is shown as "iPhone".
- The native client dials relay-only when a directory record names no direct
  address.
