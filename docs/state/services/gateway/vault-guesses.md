---
id: vault-guesses
title: Counting wrong vault passwords
kind: statechart
status: implemented
sourceRevision: "69c6eb861937dfb978c79203a0500cf7e1051034"
parent: gateway
summary: Every password try is counted before it is made. After five wrong tries
  the vault makes people wait, longer each time, and a restart starts the
  current wait again.
sources:
  - crates/nessa-vault-core/src/tries.rs
  - crates/nessa-vault-core/src/tries_proofs.rs
  - crates/nessa-vault/src/application/vault.rs
  - crates/nessa-vault/src/infrastructure/file_tries.rs
  - protocol/defaults/vault-contract.json
diagramLinks: {}
model:
  spec: tla/services/gateway/VaultGuesses.tla
  config: tla/services/gateway/VaultGuesses.cfg
modelCheck:
  sourceRevision: "69c6eb861937dfb978c79203a0500cf7e1051034"
  checker: tlc-1.7.4
  date: 2026-12-22T09:02:33.223Z
  config: tla/services/gateway/VaultGuesses.cfg
  modelDigest: 40ae6ad20c5c48cb843fc5a3aa8bbdb226a7f16ef295b85429a2a430bc40d993
  states: 138
  held:
    - TypeOK
    - EveryWrongTryIsCounted
    - NoTryBeforeTheWaitEnds
    - RecoveryNeverWaits
  broke: []
  unchecked: []
---
# Counting wrong vault passwords

A vault opened by a short password is only as strong as the number of tries it
gives away. One count covers the whole vault, not one count per paired device,
because each device would otherwise bring its own free tries.

```mermaid
stateDiagram-v2
    [*] --> Ready
    Ready --> Asking: password typed
    Asking --> Trying: computer key fetched, or not needed / count one more, saved first
    Asking --> Ready: key store has no answer, or a lock came first
    Asking --> Ready: recovery code opens the vault / count back to zero
    Asking --> Stopped: gateway stops
    Trying --> Ready: right / count back to zero
    Trying --> Ready: never judged / count as before
    Trying --> Ready: wrong, fewer than five so far
    Trying --> Waiting: wrong, five or more so far
    Waiting --> Ready: the wait ends
    Waiting --> Ready: recovery code opens the vault / count back to zero
    Trying --> Stopped: gateway stops
    Waiting --> Stopped: gateway stops
    Ready --> Stopped: gateway stops
    Stopped --> Ready: starts, fewer than five counted
    Stopped --> Waiting: starts, five or more counted / the wait starts again
```

| Event and order | What happens |
| --- | --- |
| A password is typed | If the vault needs this computer's key, the key store is asked first, with nothing else held. A second password meanwhile answers `vault_busy`. |
| The key store stalls | Only that password waits for it. The recovery code still opens the vault, and the vault's state is still answered. If the vault was opened or locked meanwhile, the password is not tried and answers `vault_busy`. |
| The key is there, or not needed | The count goes up by one and is saved before the password is tried. If the save fails, nothing is tried. |
| The gateway stops while trying | The try stays counted, whether or not anyone learned its answer. |
| The vault file could not be read | The password was never judged, so the count goes back to what it was, unless the count was cleared meanwhile. |
| Two processes use one vault | They share the saved count, and each change to it is one locked step. A process that finds a count it did not know starts the whole wait. One that finds the count moved between being let in and adding its own try tries nothing and answers `vault_busy`. |
| Fifth wrong try | Wait 30 seconds. Each later wrong try doubles the wait, up to one hour. |
| The gateway starts with five or more counted | The whole current wait starts again. No wall clock is kept, so changing the computer's clock changes nothing. |
| The saved count is missing or damaged, and the vault needs it | It reads as the longest wait. Setup and a password change save a count before they write the vault, so a missing one means someone removed it. |
| The recovery code is typed | It never waits and is never counted: 128 random bits can't be guessed. It opens the vault while a wait runs, so a paired device that keeps typing wrong passwords can't shut the owner out. |

The count is saved only for a vault that needs this computer's key. A long
password that opens the vault alone keeps its count in memory: a copied file can
be tried anywhere without waiting, and a server that reads its password from a
file must not be held at startup by an earlier wrong file.

Who made each wrong try is in the vault's audit journal, with the paired
device's own identity.

A one-shot command such as `nessa relay` waits like everyone else, and each run
starts the current wait again. Unlocking in the app clears the count.

## What this does not stop

Someone who can already change files as this user can put an older count back.
The computer key, not the wait, is what protects a copied vault.

## Bounded rule model

`EveryWrongTryIsCounted` compares the saved count with the wrong answers a
person could have learned, including at the moment the gateway stops.
`NoTryBeforeTheWaitEnds` says no password is tried while a wait is owed.
`RecoveryNeverWaits` says the recovery code is taken whenever no password is
being tried, also while the key store is asked for one.
The model uses two free tries and a top count of four in place of five and
twelve; the lengths of the waits are proved in `nessa-vault-core`.
