---
id: local-vault
title: Local vault
kind: statechart
status: implemented
sourceRevision: ec165639c1a32dd157ffa80e8f9da0eaa74736f9
summary: A passphrase unlocks encrypted local credentials for one native app session.
parent: gateway
sources:
  - crates/nessa-vault/src/application/vault.rs
  - crates/nessa-sync-client/src/local_product.rs
  - crates/nessa-vault/src/domain/passphrase.rs
  - crates/nessa-gateway-host/src/core/process_memory.rs
  - crates/nessa-vault/tests/passphrase_change.rs
  - crates/nessa-vault/src/infrastructure/encrypted_file.rs
  - crates/nessa-vault/tests/lifecycle.rs
  - crates/nessa-gateway-machines/src/local_vault/mod.rs
  - crates/nessa-gateway-machines/src/local_vault/legacy_github.rs
  - crates/nessa-server/src/composition/vault_session.rs
  - src-tauri/src/vault/infrastructure/process.rs
  - src-tauri/src/vault/application/biometrics.rs
  - src-tauri/src/vault/infrastructure/keychain.rs
  - crates/nessa-keychain/src/quiet/mod.rs
  - src-tauri/src/vault/infrastructure/command.rs
  - src/vault/ui/provider.tsx
  - src/vault/ui/change-control.tsx
  - src/vault/ui/change-dialog.tsx
  - src/vault/model/recovery-code.ts
  - src/vault/ui/dialog.tsx
  - src/vault/ui/code-control.tsx
  - verification/eval/desktop/stories/vault-onboarding-quiet.ts
diagramLinks: {}
diagramDetails: []
model:
  spec: tla/services/gateway/VaultOpening.tla
  config: tla/services/gateway/VaultOpening.cfg
modelCheck:
  sourceRevision: ec165639c1a32dd157ffa80e8f9da0eaa74736f9
  checker: tlc-1.7.4
  date: 2026-12-22T10:01:11.459Z
  config: tla/services/gateway/VaultOpening.cfg
  modelDigest: 6c12a5711659d2c0d1b85e7984cb8e9699e6a9c601361219161797177b5a435f
  states: 28
  held:
    - LiveOwner
    - GenerationFence
    - VerifiedKey
  broke: []
  unchecked: []
---
# Local vault

A password of fifteen characters or more opens the vault alone. One of four to
fourteen also needs this computer's own key and a recovery code the person has
typed back; see [the ways into the vault](vault-locks.md). Common passwords,
repeats and runs such as 1234 are refused. Protected GitHub
use can ask later if setup was skipped. Unlock lasts across window reloads until
Nessa quits, the gateway restarts, or the owning app explicitly locks the vault.
Ordinary workspace use can continue while protected data is locked. The desktop
window asks to unlock at launch only after its workspace's first read from the
gateway succeeds, so the dialog never asks a gateway that is still starting.

```mermaid
stateDiagram-v2
    [*] --> Unconfigured: no encrypted vault
    Unconfigured --> Deriving: create with accepted passphrase
    Locked --> Deriving: unlock request
    Locked --> Unlocked: recovery code opens it
    Deriving --> Unlocked: verified encrypted receipt and live owner
    Deriving --> Locked: wrong passphrase or owner closes
    Deriving --> Locked: owning connection locks and fences publication
    Unlocked --> Locked: app socket closes or explicit lock
    Locked --> Locked: everyone waits after five wrong passwords
    Unlocked --> Changing: owner admits passphrase change and seals
    Changing --> Locked: committed, unchanged or uncertain replacement
    Unlocked --> Unlocked: encrypted entry committed
```

The diagram follows configured storage once creation commits. A creation failure
before the encrypted receipt leaves it unconfigured. A failure after a durable
receipt preserves the file and requires unlock; Nessa never silently resets it.

The shared vault uses Argon2id with 64 MiB memory, three iterations and one lane,
then XChaCha20-Poly1305 with a fresh nonce for each atomic file write. Its fixed
format bounds file size, entry count and secret size. SQLCipher encrypts the inbox
and its rollback journal using a separate random key held in that vault. The
passphrase and derived key are not stored beside the encrypted files. A copied
vault with a long password can still be guessed offline, so that password should
be unique; one with a short password also needs the key in this computer's key
store. Nessa cannot recover a forgotten passphrase, but the person's own recovery
code opens the vault. A separate Settings action changes a known
passphrase after unlock and leaves the vault locked afterward.
Intent audit delivery releases the state mutex before change admission. An
explicit owner lock can therefore fence a blocked intent; admission rechecks the
live owner and captured generation before taking the key. Lost replies are
not retried automatically; the app explains how to try the new phrase, then the
old phrase, without claiming the replacement was cancelled. The change and
recovery dialog owns foreground prompting until the person closes it or explicitly
chooses Unlock. Background protected-use prompts cannot cover that guidance;
source replacement and requester disposal release their own UI ownership. This does not protect against malware
running as the user while Nessa is unlocked.

One native app retains one authenticated child connection over private pipes.
Window reloads share that connection. Closing its input interrupts pending work
and invalidates the unique server-side owner before a late key can publish.
Another app connection cannot take over or lock a live owner's unlock, or
cancel its pending derivation. The admitted opening reserves that connection
until it settles, including audit failure or closure.
GitHub credential cache and secret-entry work retain the unlock generation that admitted them.
A delayed result cannot overwrite or delete a newer session's credentials.
Locking terminates a pending sign-in with its original operation and caller,
even when the key-close audit reports failure. Secret
access remains subject to the gateway's existing credential and Cedar checks.

Existing GitHub credentials and inbox keys may need one final OS-store unlock for
import. Nessa verifies encrypted receipts before deleting each old entry. Missing
keys, unreadable data or failed retirement preserve the old ciphertext and refuse
protected use. The recovery code does not wait for that import: it opens the vault
without reading any OS entry, and the next opening with the password finishes the
import. After a successful import, the only OS entry
the vault reads is this computer's own vault key. A status read says whether a
short password can be used here. It never brings up a macOS dialog: a key that
macOS would ask the person about counts as there, and is only read to unlock.

In the window, setting up or changing to a short password shows a new recovery code
and takes it typed back before the password is sent again. The unlock dialog also
takes the code, then offers a new password. Settings › Security shows since when
the code is set and makes a new one. A lost answer to a confirmation is never sent
again. [Vault screens](../../../../design/features/desktop/vault-screens.md) holds
the rules and the step's own diagram.

Wrong passwords are counted for the whole vault, with waits that grow and, for a
vault with a short password, survive a restart. [Counting wrong vault
passwords](vault-guesses.md) owns that.

A bounded local audit records lifecycle and named-entry changes without passwords,
keys, tokens or event payloads. Audit failure refuses new unlocks and writes;
locking still clears retained key material. Cloudflare's existing relay remains
on Free and sees incoming webhook plaintext before encrypted retention. This vault
does not provide end-to-end webhook encryption.

Direct CLI relay commands use `--passphrase-stdin` for a process-scoped unlock.
Passphrases are never command arguments or environment settings. The native
`vault session` pipe protocol is app infrastructure, not a stored-secret read API.

Pending-opening ownership, setup strength, checked Linux
process protections and same-format passphrase change preserve the encrypted format.
The gateway remains trusted with the full decrypted map. Rollback protection,
independently authenticated audit history and full same-user isolation require
separate architectural work. See the [vault security boundary](../../../../crates/nessa-vault/README.md#security-boundary).

## Touch ID unlock (macOS)

On a Mac that can check a fingerprint, the unlock dialog offers "Use Touch ID to
unlock next time", ticked. The gateway still only takes a passphrase, so the app
host keeps it: after the gateway accepts a typed unlock (or setup) that asked to
remember, the host saves the passphrase in the login keychain with the enrolled
fingerprints' state hash. On a later unlock the dialog asks for the fingerprint
once on its own; the host uses the keychain item only after the prompt passes
and sends an ordinary unlock down the same vault session.

```mermaid
stateDiagram-v2
    [*] --> NotKept
    NotKept --> Kept: typed unlock accepted with Use Touch ID ticked
    Kept --> Kept: fingerprint passes and the gateway unlocks
    Kept --> Kept: passphrase changed (copy replaced)
    Kept --> NotKept: fingerprints added or removed
    Kept --> NotKept: gateway refuses the copy as a wrong passphrase
    Kept --> NotKept: turned off in Settings
    Kept --> NotKept: another build of the app, signed differently, is opened
```

`KeptPassphrase` is the one owner of whether a copy is kept and of every
write to the keychain item. The window hears the gateway's answer before the
save. Saves, replacements and turn-offs run one at a time on one writer, in
the order they were asked, so a turn-off is never undone by a save asked
before it and never undoes one asked after it. Asking for a write updates
what is kept at once (a save: kept; a turn-off: not; a replacement: as it
was), and once the last write asked has run, the writer sets it from the
item itself, so a save that failed reads as not kept. While writes are
queued, a status read answers from that (not kept, if it was never learned)
and never touches the item; with
none queued it reads the item, so a copy removed outside the app reads as
gone.

The app reads and writes its keychain items through `nessa-keychain`'s `quiet`, which
switches the keychain's own dialogs off for that call. So macOS never asks for
the Mac's password for them. An item that another build of the app saved, signed
with another certificate or with none, refuses this build: it reads as not
kept, the person types the vault password once, and the save replaces the item
so that this build can read it. Updating it in place would leave it
unreadable. A locked keychain also refuses, but nothing it holds is replaced or
dropped for that.

An unlock that was typed with Touch ID unticked also drops an item that this
build can't read, so no password stays behind that Settings can't show.

A keychain call can still take long. So only a person turning Touch ID off waits
for the writer: Settings answers once the copy is gone, so a quit right after
cannot leave one. An unlock never sits on "Unlocking…" behind it.

The gateway's own item, this computer's key for a short password, can't be
replaced, because a short password doesn't open the vault without it. After a
build with another signature, macOS asks for that one at the first unlock that
needs it, and "Always Allow" ends it for that build. API keys saved for agents
are also read by the gateway and can ask the same way. A build on a Mac with an Apple
Development certificate keeps its signature, so nothing is asked again; see
[development-identity.mjs](../../../design/module-notes/scripts.md#scriptsdesktopdevelopment-identitymjs).

A fingerprint unlock reads the item outside the writer's order. When the copy
it read no longer matches the fingerprints, or the gateway refuses it, it is
dropped, but only if no write was waiting when it read and none was asked
since: a save asked since replaces that copy anyway. A save still queued when
the app quits is lost, and the next read of the item says so. If the writer
cannot start, the app tries to drop any copy and offers no Touch ID at all. An app at the `ci` stage (automation, the demo's window under a home of
its own) never offers Touch ID and never reads or writes the keychain.

A dismissed prompt leaves the passphrase form and a Use Touch ID button; it is
not shown as a failure and is not asked again on its own for that request. The
keychain item's access list trusts only the app's own signature; the fingerprint
gate is the app's, not the keychain's, because a biometric keychain access
control needs an entitlement the Developer ID app does not carry. Anyone who can
run code as the app while it is open can unlock the vault either way. Other
platforms, and browser development, never offer it.

## Bounded rule model

Owns conditional unlock publication against the actual live connection and explicit-lock generation. Derived key success alone does not unlock. Passphrase strength, rate limits, create durability, passphrase replacement and encrypted entry mutation require separate contracts and are excluded. This finite abstraction checks safety only. It does not execute or verify the implementation, promise eventual completion, or qualify external effects. Existing source checkpoints and historical test receipts retain their earlier scope. The scoped model review inspected `crates/nessa-vault/src/application/vault.rs`.
