# Short vault passwords and the recovery code

## User intent

Saurav (2026-12-22, project thread "Allow a 4-digit vault password"): "i think
we should allow making nessa vault password 4 digit numbers or more right now
its too much i feel like". On approving a new computer: "yeah a connected device
can authorise".

A short code must never be the only thing protecting a copied vault file: ten
thousand codes take about half an hour to try at the vault's own hashing cost.

Sources:

- [Counting wrong vault passwords](../../../docs/state/services/gateway/vault-guesses.md),
  [the ways into the vault](../../../docs/state/services/gateway/vault-locks.md) and
  [the account key follows the recovery code](../../../docs/state/services/gateway/vault-code-follows.md)
  own the charts and the TLA+ models.
- [Local vault](../../../docs/state/services/gateway/local-vault.md) and
  [ADR 1152](../../../docs/adr/todo/1152-local-vault.md) own the vault.

## Decisions

- The length decides the protection. 15 characters or more open the vault alone.
  4 to 14 also need a random key kept in this computer's key store.
- A short password needs a recovery code the person has typed back, because a
  lost key store would otherwise lose the vault.
- One person has one recovery code. It makes two key pairs: X25519, to which the
  vault and the cloud account key are locked, and Ed25519, which approves a new
  account key. The vault keeps only the two public halves, always together, so a
  stolen computer can open what it could open but can't approve a new account key.
- One count of wrong passwords for the whole vault. A paired device that types
  wrong passwords can make the owner wait, and the recovery code opens the vault
  meanwhile.

## Observations and assumptions

- A computer without a key store, or whose key store is locked or refuses, takes
  only the long password. Setting up a server from a password file takes only a
  long password too.
- Someone who can write files as this user can put an older count back. The
  computer's key is what protects a copied vault, not the wait.
- Time for waits is monotonic. A restart starts the whole current wait again.
- The macOS login keychain and Touch ID are checked on a Mac, not in the cloud.

## Requirements

- **VAULTSHORT-001**: A password of 15 characters or more opens the vault alone; one of 4 to 14 also needs the computer's key; a shorter one is refused.
  Required scenarios: length-decides, unlock-floor
- **VAULTSHORT-002**: A new password that repeats, runs up or down by one, or is in the lists of common codes and passwords is refused.
  Required scenarios: obvious-codes-refused, ordinary-codes-taken
- **VAULTSHORT-003** [model]: A vault with a short password always has a computer key and a confirmed recovery code beside it, a code nobody typed back opens nothing, a saved computer key is never replaced, and every change of password or code retires the data key.
  Model rules: vault-locks#ShortNeedsTheComputer, vault-locks#ShortHasARecoveryCode, vault-locks#OnlyASeenCodeOpens, vault-locks#ComputerKeyIsKept, vault-locks#OldCopiesStayOld
- **VAULTSHORT-004**: A copied vault file with a short password does not open with that password on another computer; the refusal names the missing key and is not counted as a wrong password.
  Required scenarios: copied-file, key-store-lost, key-store-refuses, key-save-not-kept
- **VAULTSHORT-005**: A short password without a confirmed recovery code, or without a key store, is refused and writes nothing.
  Required scenarios: no-code, no-key-store
- **VAULTSHORT-006** [model]: Every try is counted before it is made, none is made while a wait is owed, and the recovery code never waits.
  Model rules: vault-guesses#EveryWrongTryIsCounted, vault-guesses#NoTryBeforeTheWaitEnds, vault-guesses#RecoveryNeverWaits
- **VAULTSHORT-007**: The fifth wrong password starts a wait of 30 seconds that doubles with each later one up to an hour, across restarts for a vault that needs the computer's key; a missing or damaged count there is the longest wait.
  Required scenarios: waits-double, waits-survive-restart, count-missing, count-shared-by-devices, right-password-resets, unjudged-try-given-back, setup-keeps-the-count, many-processes-guessing-together
- **VAULTSHORT-008**: The recovery code is 28 letters and digits in groups of four; case, spaces, dashes and the look-alikes O, I and L are forgiven, and a mistyped letter is refused before it is tried.
  Required scenarios: reads-back, one-wrong-letter, published-vectors
- **VAULTSHORT-009**: The recovery code opens the vault without the computer's key, during a wait and while the key store stalls; the vault then asks for a new password before it makes a new code.
  Required scenarios: opens-on-another-computer, opens-during-a-wait, password-first, a-stalled-key-store-holds-up-no-recovery-code
- **VAULTSHORT-010** [model]: Whenever the account key is locked to another code than the vault, the vault says it needs locking again.
  Model rules: vault-code-follows#AccountFollowsTheCode
- **VAULTSHORT-011**: A vault made before recovery codes opens with its password as before, and becomes the new layout when a code is confirmed, keeping every entry and its password. A password under 15 characters has to be changed first.
  Required scenarios: earlier-file-opens, earlier-file-gains-a-code, earlier-short-password-first, old-copy-stays-old
- **VAULTSHORT-012**: Only a connection that may manage credentials makes, confirms or uses a recovery code. The code is answered once, and is in no log or record.
  Required scenarios: wire-lifecycle, wire-refused
- **VAULTSHORT-014**: When the write of a new code can't be confirmed, the vault locks and the answer says to keep both codes; the vault still opens with its password and with whichever code it holds.
  Required scenarios: new-code-not-confirmed
- **VAULTSHORT-013**: A person who never had a vault makes a code, types it back, sets a four-digit password, restarts Nessa and opens the vault with it.
  Required scenarios: four-digits-end-to-end
- **VAULTSHORT-015**: After failed or unconfirmed saves and restarts, in any order, one password the person was told may hold and one such recovery code open the vault, and what was kept is there.
  Required scenarios: an-owner-always-gets-back-in
- **VAULTSHORT-016**: A damaged journal of vault events never keeps the owner out. It is set aside beside the new one with its bytes unchanged. A journal that can't be read or written still refuses, and so does a wrong new record.
  Required scenarios: damaged-records-are-set-aside-and-a-new-journal-starts, each-damaged-journal-is-kept, a-wrong-new-record-leaves-the-journal

## Plan

- [x] `nessa-vault-core`: password, tries and recovery-code rules with proofs.
- [x] `nessa-hpke`: the sealed-box functions the webhook inbox already uses, shared with the vault. The account key's locks follow the Nessa Cloud contract, which names another cipher, and belong to `nessa-cloud-sealing`.
- [x] `nessa-vault`: the second file layout, computer key and saved count.
- [x] Wire, native host, client and readers; the unlock dialog takes four characters. The full screens are chunk D7.

## Verification

- Models with their probes: `node scripts/state-docs/probe-models.mjs --page=vault-locks --page=vault-guesses --page=vault-code-follows`.
- `cargo test -p nessa-vault-core -p nessa-hpke -p nessa-vault`, and Kani for `nessa-vault-core`.
- `crates/nessa-gateway/tests/product/socket/vault.rs` for the wire.
- On a Mac: save and read the real keychain item, after an app update and after a local rebuild, and Touch ID with a short password.
