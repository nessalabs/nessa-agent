# Local passphrase vault

This reusable library owns passphrase validation, one connection's unlock lifetime,
and named entries in an authenticated encrypted private file. It has no provider,
UI or network dependency, and reaches the computer's key store only through its
`DeviceKeyStore` port. `nessa-vault-core` owns the password, waiting and recovery
code rules. [ADR 1152](../../docs/adr/todo/1152-local-vault.md)
owns the ordering table; application integration is tracked by #1152.

```text
connection owner -> Session -> Vault -> Repository <- EncryptedFileVault
request clones  -> Lease      |           |
                              +-> Audit <- FileAudit <- ObservationClock
                              +-> Clock
EncryptedFileVault -> DeviceKeyStore <- the gateway's key store entry
                   -> nessa-hpke (the recovery lock)
```

Arrows name calls/ownership or port implementation. A request's lease clone does
not keep the unique connection owner alive. Session close invalidates admission
before an in-flight derivation may publish. Other sessions cannot take over a
live unlock or cancel its pending derivation (`another_connection_cannot_cancel_an_unlock_still_deriving_its_key`). Repository IO is blocking and composed onto a bounded blocking
worker by its consumers. Already-admitted repository operations may finish. Generation-scoped entry access
compares its captured unlock identity under the key mutex; stale consumer work
cannot read, overwrite or delete a newer session's entry.

A password goes through Argon2id with the fixed bounded parameters in
`protocol/defaults/vault-contract.json`. A password under 15 characters is hashed
together with a random key from the computer's key store, so copied files alone
can't be guessed. There are two layouts:

- **01**, without a recovery code: the hash is the key of the entries.
- **02**, with one: a random data key encrypts the entries. The header keeps that
  key twice, once under the password's hash and once sealed to the public half of
  the recovery code. The code itself is never saved.

Entries are XChaCha20-Poly1305 with a fresh 24-byte nonce per write, and the whole
header is authenticated associated data. The encrypted map owns its secret
allocations; the derived key, owned Argon2 block allocation and transient
plaintext/base64 buffers zeroize when dropped. Argon2 scratch is passed explicitly,
with the dependency zeroize feature enabled; its allocating convenience method
does not erase that allocation. No key or passphrase is serialized.
Private temp publication, directory sync, receipt verification and a shared file
lock preserve durable truth on retry and competing writers. Wrong input and
corruption preserve ciphertext rather than initializing a replacement.

The metadata audit is separate and writable while locked. Its bounded journal
records caller identifiers, connection/operation identity, transition, cause and
result and injected UTC observation time, and contains no secret values. Secret Debug formatting is redacted. Audit failure refuses unlock publication;
close still removes its key before reporting audit failure. Restored rows must satisfy
the same action/state/target and identity contract as new observations, with a
contiguous retained sequence. Invalid history is refused before replacement or
retention; UTC clock reversal and valid suffixes starting above one remain valid.

`cargo test -p nessa-vault` exercises real encrypted files and audit persistence,
including connection-close/KDF races, audit faults, corruption, quota admission,
multiple writers and the waits after wrong passwords. Clock, key store and IO
faults are substituted through public ports. The `test-support` feature carries a
key store that can refuse, forget, stall or answer rubbish, and
`keeps_one_device_key`, which every key store has to pass. The library does not
implement UI or keychain migration; those are owned by its consumers.

## Security boundary

The gateway is trusted with every entry while unlocked. Reading one entry decrypts the whole
map. Erasing owned allocations reduces residual bytes after use, but does not
exclude a process that can read gateway memory, swap, core dumps or a live copy.
This library does not install anti-debugging, memory-lock or process isolation
controls. Private file permissions separate OS users, not arbitrary processes
running as the gateway user.

One gateway namespace composes one vault and one unlock scope. Independent
namespaces get independent random salts. Namespace directories alone do not
provide cryptographic gateway isolation. The format does not provide rollback
protection or an authenticated, independently durable audit history. Deployment
isolation and a separately trusted freshness anchor are required before claiming
those protections.

Wrong passwords are counted once for the whole vault: five are free, the next wait
is 30 seconds, and each wrong password after it doubles the wait up to an hour.
The try is counted before the password is judged and given back if it never was.
With a short password the count is kept in a file beside the vault, so a restart
does not end a wait. Someone who can write that file can also copy the vault, and
there the computer's key is the protection. A recovery code never waits: 128
random bits can't be guessed.

A new password needs 15 characters to stand alone. One of 4 to 14 needs a key
store and a recovery code the person typed back. A public licensed list of common
passwords and codes, runs such as 1234 and repeated text are refused. The finite
check does not claim to recognize every guessable phrase; no password is sent to a
checking service.

The key store can stall, so it is asked with nothing held: `Repository::key_to_open`
and `key_to_lock` run before the derivation permit, the key state and the file lock
are taken. One password at a time waits for it, no other connection can cancel that
password, and it opens nothing if the vault was opened or locked meanwhile. The
connection that has the vault open can always lock it. A computer key is made under
a lock file of its own, is read back before it is used, and is never replaced.
Only `WrongPassphrase` from `Repository::unlock` means a password was judged.
A password that cannot be changed because the key store refused is recorded too.
The order of the locks is asking, derivation, state, then files.

`Vault::recovery` answers the recovery lock only once the held key proves nobody
else wrote it; `recovery_set_at` is read without a key and is for display only.
The code makes two key pairs from its random bits: one opens what is locked to the
code, the other approves a new account key (`RecoveryKey::approve`). Their public
halves are one value, `RecoveryPublicKey`, so neither is kept, changed or taken from
another computer without the other. `protocol/fixtures/recovery-code.json` holds the
published vectors for both.

`use_persons_code` locks the vault to the public half set on another computer: it
must come from the owner's own verified account key, never from the cloud's word
alone. It keeps the mark that says the account key still has to follow, and only
`account_locked` for this vault's own code clears that mark. When the write of a new
code is uncertain, or has no record, the vault locks and the person keeps both codes.

`application/evidence.rs` is the one list of rows the vault writes and the journal
accepts. A debug build stops on a row that is not in it.

Ordinary passphrase change keeps the file's layout and recovery lock and leaves the vault
locked after admission. A private temporary replacement must preserve and verify
all entries before publication. Storage commitment and audit acknowledgement stay
separate, including an uncertain replacement. A lost response must not be retried
automatically; the person can explicitly unlock with the new phrase, then the old
phrase if needed. Historical copies remain decryptable with their original phrase.
Second-factor enrollment is not implemented.

The gateway's Linux bootstrap separately establishes checked process-local core
and dumpability protections before command dispatch. This library does not set
process policy itself. Locked-memory/swap protection and full OS-user isolation
are separate deployment and allocation concerns.
