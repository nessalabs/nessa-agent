# The account key

## User intent

My things in Nessa Cloud can be opened only by me and the people I share them
with. A new computer, browser or server of mine gets in when I say so on one I
already use, and both show the same number. If I lose every device, my recovery
code still gets me in.

The formats and the service's own rules are in the
[keys contract](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/keys/keys.md).
This file holds what the gateway decides. The charts and models are in
[Let a new device into the account key](../../../docs/state/services/gateway/account-device-approval.md) and
[Keep, replace and re-lock the account key](../../../docs/state/services/gateway/account-key-keeping.md).

## Requirements

- **ACCTKEY-001** [provable]: A device lets another one in only after the person entered the number shown on it, before the approval ends, and only with the key and nonce that fit the promise it kept.
  Proof: `proof_acctkey_001`
- **ACCTKEY-002** [provable]: Each device keeps the first value it reads from the other and never takes a second.
  Proof: `proof_acctkey_002`
- **ACCTKEY-003** [provable]: A new device counts as in only after the person confirmed on it, and only with a secret that gives the public key it was answered with.
  Proof: `proof_acctkey_003`
- **ACCTKEY-004** [model]: A dishonest service never gets the account secret, and never makes a new device join an account of its own, restarts included.
  Model rules: gateway-account-device-approval#OnlyTheNewDeviceIsLetIn, gateway-account-device-approval#NeverInAStrangersAccount, gateway-account-device-approval#InMeansLetIn
- **ACCTKEY-005** [model]: Two devices making the first key at once end with one key, and a crash or a lost answer never leaves a stored key nobody can go on from.
  Model rules: gateway-account-key-keeping#OneFirstKey, gateway-account-key-keeping#SomebodyCanGoOn
- **ACCTKEY-006** [provable]: A device never accepts a record older than the newest it has seen, and a different public key only as a next version.
  Proof: `proof_acctkey_006`
- **ACCTKEY-007** [model]: A device that was shut out stays out until it is let in again, whatever the order of changes, and no device decides on an older record.
  Model rules: gateway-account-key-keeping#ShutOutStaysOut, gateway-account-key-keeping#NeverDecidesOnOlder
- **ACCTKEY-008** [provable]: The vault's "needs locking again" mark is cleared only when the stored record holds this vault's code. A marked vault never takes the stored code. Upkeep always comes to rest.
  Proof: `proof_acctkey_008`
- **ACCTKEY-009** [provable]: Locking an artifact's keys again always ends with one key version, locked for the newest account key and without servers unless they are wanted, and never removes a version a copy still uses.
  Proof: `proof_acctkey_009`
- **ACCTKEY-010** [model]: A new recovery code is never lost to an older one, offline or after a crash, and a vault without the mark has a code the cloud has held.
  Model rules: gateway-account-key-keeping#UnmarkedMeansStored, gateway-account-key-keeping#NewCodeIsKept
- **ACCTKEY-011**: Both devices show the same six digits. The new one is in only after the person entered them on both, within ten minutes. Either side can stop. Restarts, lost answers and slow answers lose nothing.
  Required scenarios: both-devices-show-the-same-number-and-the-new-one-gets-in, a-wrong-number-lets-nobody-in, an-approval-ends-after-ten-minutes, either-side-can-stop, restarts-and-lost-answers-do-not-break-an-approval, a-device-let-in-twice-or-again-keeps-working, waiting-work-is-told-when-the-key-is-ready-and-when-it-is-gone
- **ACCTKEY-012**: When the service swaps a key or an answer, the numbers differ or no number is shown. A record of a stranger's account is refused even after the numbers matched.
  Required scenarios: a-swapped-key-changes-the-number, a-key-that-breaks-its-promise-is-never-shown-a-number, a-strangers-account-is-refused-after-the-numbers-matched, a-promise-or-name-of-another-shape-is-not-kept
- **ACCTKEY-013**: The first account key needs a recovery code. Two devices making it at once end with one. A crash at any write, or a lost answer, still ends in a key this device can use.
  Required scenarios: the-first-key-needs-a-recovery-code, two-devices-making-the-first-key-end-with-one, a-crash-at-any-write-or-answer-leaves-a-key-to-go-on-from
- **ACCTKEY-014**: With every device lost, only the person's recovery code gets a new device in. Another computer takes the person's one code when its vault was just opened. A new code replaces the old one through crashes and offline times.
  Required scenarios: losing-every-device-takes-the-recovery-code, a-second-computer-takes-the-persons-one-code, a-new-code-replaces-the-old-one-through-crashes-and-offline-times
- **ACCTKEY-015**: Removing a device makes a new account key. The removed device drops what it holds at its next contact and can't open keys made later. The last device can't be removed.
  Required scenarios: a-removed-device-is-out-and-things-made-later-stay-closed-to-it, a-crash-while-removing-a-device-finishes-with-one-new-key, the-last-or-an-unknown-device-is-not-removed
- **ACCTKEY-016**: An older, unsigned, missing or strange record changes nothing on a device that is in.
  Required scenarios: an-old-or-strange-record-is-refused
- **ACCTKEY-017**: A shared key opens for the person it is locked for and nobody else. A replaced key goes on to the people who still have access. A person whose key changed without a signature from the old one is not shared with until the person here says so.
  Required scenarios: a-shared-key-opens-for-the-person-and-nobody-else, people-keep-access-when-keys-are-replaced-and-leave-when-removed, a-person-whose-key-was-swapped-is-not-shared-with-until-trusted-again, sharing-twice-leaves-one-entry-and-both-see-the-same-code, a-key-the-service-made-or-changed-is-never-used, a-persons-next-key-counts-only-when-the-old-one-signed-it
- **ACCTKEY-018**: Nothing is sent or kept while the vault is locked, nobody is signed in or the audit can't be written. An answer that arrives after signing out is dropped.
  Required scenarios: nothing-happens-while-locked-signed-out-or-unaudited, signing-out-while-waiting-keeps-nothing-for-the-next-person
- **ACCTKEY-019**: Turning server access on reaches every artifact key. Turning it off gives each one a new version without servers, and removes the old one only when no copy uses it.
  Required scenarios: server-access-reaches-every-key-and-leaves-with-a-new-one, a-version-a-copy-still-uses-is-never-lost, a-choice-made-while-keys-are-locked-again-is-not-lost
- **ACCTKEY-020**: One key id gives one artifact key, through crashes, races and two devices asking. The caller picks the id and keeps it. While keys are being replaced, the old one is not handed out for new things. Removing a key removes every version.
  Required scenarios: one-key-id-gives-one-key-through-crashes-and-races, a-race-for-the-first-version-ends-with-the-stored-key
- **ACCTKEY-021**: A copy counts as the owner's only when the owner's account key signed exactly those words. The owner can check it with the key version before, others only with the newest.
  Required scenarios: a-copy-is-the-owners-only-when-the-owner-signed-those-words

## Known limits

- Someone who gets in with only the recovery code can't tell a swapped account key from the real one until their old things fail to open. The contract accepts this.
- The first time you share with a person, the service tells you their key. It is kept from then on.
- Nessa's servers may have seen a key they were given. Turning server access off protects what is made or sealed again afterwards.

## Plan

- [x] `formats` The locks, signatures and numbers, held to the contract's test values, in `nessa-cloud-sealing`.
- [x] `models` Two TLA+ models with their controls.
- [x] `rules` The decisions, without any I/O, in `nessa-account-key-core`.
- [x] `service` What runs them, the calls to the key service and a stand-in for it, in `nessa-account-key`.
- [ ] `gateway` The saved state in the vault, the `accountKey.*` methods, audit and wiring.

## Adversarial review

Pending.

## Verification

- Kani proofs in `crates/nessa-account-key-core/src/*_proofs.rs`.
- TLC on both models, and every control in `scripts/state-docs/probes/`.
- `crates/nessa-account-key/tests/approval.rs` and `keeping.rs` run whole devices against the stand-in key service. `directory.rs` holds the stand-in and the HTTP calls to the same answers.
