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

## Plan

- [x] `formats` The locks, signatures and numbers, held to the contract's test values, in `nessa-cloud-sealing`.
- [x] `models` Two TLA+ models with their controls.
- [x] `rules` The decisions, without any I/O, in `nessa-account-key-core`.
- [ ] `service` What runs them, its saved state, the calls to the key service and a stand-in for it.
- [ ] `gateway` The `accountKey.*` methods, audit and wiring.

## Adversarial review

Pending.

## Verification

- Kani proofs in `crates/nessa-account-key-core/src/*_proofs.rs`.
- TLC on both models, and every control in `scripts/state-docs/probes/`.
