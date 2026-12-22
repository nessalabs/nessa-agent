---
id: vault-locks
title: The ways into the vault
kind: statechart
status: implemented
sourceRevision: "69c6eb861937dfb978c79203a0500cf7e1051034"
parent: gateway
summary: The vault has a separate lock for each way in. A short password also
  needs this computer's own key and a recovery code the person has confirmed.
sources:
  - crates/nessa-vault-core/src/protection.rs
  - crates/nessa-vault-core/src/recovery_code.rs
  - crates/nessa-vault/src/application/vault.rs
  - crates/nessa-vault/src/infrastructure/encrypted_file.rs
  - crates/nessa-vault/src/infrastructure/device_key.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/VaultLocks.tla
  config: tla/services/gateway/VaultLocks.cfg
modelCheck:
  sourceRevision: "69c6eb861937dfb978c79203a0500cf7e1051034"
  checker: tlc-1.7.4
  date: 2026-12-22T09:02:34.517Z
  config: tla/services/gateway/VaultLocks.cfg
  modelDigest: 9226e49afd84705d545deaf014d64b74fc7010003c0ffd94e9e911cb0e0fb6d5
  states: 825
  held:
    - TypeOK
    - ShortNeedsTheComputer
    - ShortHasARecoveryCode
    - OnlyASeenCodeOpens
    - ComputerKeyIsKept
    - OldCopiesStayOld
  broke: []
  unchecked: []
---
# The ways into the vault

```mermaid
stateDiagram-v2
    [*] --> NoVault
    NoVault --> LongPassword: long password
    NoVault --> CodeConfirmed: code made, typed back
    CodeConfirmed --> LongPasswordAndCode: long password
    CodeConfirmed --> ShortPasswordAndCode: short password, computer key saved
    LongPassword --> LongPasswordAndCode: code made, typed back
    LongPasswordAndCode --> ShortPasswordAndCode: change to a short password, computer key saved
    ShortPasswordAndCode --> LongPasswordAndCode: change to a long password
    LongPasswordAndCode --> LongPasswordAndCode: new code
    ShortPasswordAndCode --> ShortPasswordAndCode: new code
```

| Way in | What it takes | Works from a copied file |
| --- | --- | --- |
| Long password (15 or more characters) | The password | Yes, for someone who knows it |
| Short password (4 to 14 characters) | The password and the key in this computer's key store | No |
| Recovery code | The code | Yes, for someone who holds it |

| Event and order | What happens |
| --- | --- |
| Short password, no confirmed code | Refused: `vault_recovery_code_needed`. |
| Short password, key store absent, locked or refused | Refused: `vault_device_key_unavailable`. Nothing is written. |
| Short password, no key saved yet | Make one, save it, read it back, then write the vault. A stop in between leaves a key nobody uses, never a vault without its key. |
| Short password, a key is already saved | Use it. A saved key is never replaced, because a vault may need it. |
| Opening with a short password, and the saved key is gone or another one | Refused: `vault_device_key_missing`, and not counted as a wrong password. The recovery code still opens the vault. |
| A code is made but never typed back | It opens nothing and is forgotten when the vault locks or the connection closes. |
| The write of a new code, or its audit record, can't be confirmed | The vault locks and answers `vault_recovery_code_not_confirmed`. The person keeps both codes until one opens the vault. |
| A code is made in a vault from before recovery codes, with a password under 15 characters | Refused: `vault_password_change_needed`. That password would otherwise stay the only protection. |
| Password changed, or a new code confirmed | The vault gets a new data key, so an old copy with its old password or old code can't open newer data. |
| Another computer already has the person's code | This vault takes that code's public half instead of making its own, with a new data key. One person has one code. |
| Opened with the recovery code, then asking for a new code | Refused until a new password is set: `vault_password_change_needed`. |

## Bounded rule model

`ShortNeedsTheComputer` and `ShortHasARecoveryCode` say what a short password
always has beside it. `OnlyASeenCodeOpens` says a code locks the vault only
after the person typed it back. `ComputerKeyIsKept` says the key a vault needs
is in the key store unless something outside Nessa removed it after the vault
came to need it.
`OldCopiesStayOld` says every write that retires a password or code also
retires the data key: an unlocked vault holds the key its password lock is wrapped
with, so a new code can wrap a new data key for the same password. Keeping the cloud account on the same code is
[its own page](vault-code-follows.md). The model does not cover the cryptography,
or a key store that answers with a wrong key; the file tests do.
