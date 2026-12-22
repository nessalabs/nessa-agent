---
id: vault-code-follows
title: The account key follows the recovery code
kind: statechart
status: implemented
sourceRevision: "6609a017c98d1bfc9115a657c593df97695fbc9e"
parent: gateway
summary: One recovery code opens the vault and the cloud account. A new code
  marks the vault until the account key is locked to it too.
sources:
  - crates/nessa-vault/src/application/vault.rs
  - crates/nessa-vault/src/infrastructure/encrypted_file.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/VaultCodeFollows.tla
  config: tla/services/gateway/VaultCodeFollows.cfg
modelCheck:
  sourceRevision: "6609a017c98d1bfc9115a657c593df97695fbc9e"
  checker: tlc-1.7.4
  date: 2026-12-22T10:01:12.662Z
  config: tla/services/gateway/VaultCodeFollows.cfg
  modelDigest: 28de348d0f9e632067d0736eb00ec687ccb99275c628de9ecc103f2ad127cbf1
  states: 185
  held:
    - TypeOK
    - AccountFollowsTheCode
  broke: []
  unchecked: []
---
# The account key follows the recovery code

The vault's half is built: the lock, the mark, and taking the person's code. No
cloud account key exists in the app yet, so nothing calls `use_persons_code` or
`account_locked` until the change that adds it.

```mermaid
stateDiagram-v2
    [*] --> NoCode
    NoCode --> NeedsLocking: code typed back
    NeedsLocking --> NeedsLocking: another code, or the person's code taken from the account
    NeedsLocking --> Following: account locked to this vault's code
    Following --> NeedsLocking: new code typed back
    Following --> Following: the person's code taken from the account
```

| Event and order | What happens |
| --- | --- |
| New code confirmed | The vault's recovery lock and the "needs locking again" mark are written in one save. |
| The person's code taken from the account | The recovery lock changes and the mark stays as it was, because an earlier lock request may still have reached the account. |
| The account is locked to the code this vault has now | The mark is cleared. |
| The account is locked to an older code | The mark stays, and the account is locked again. |
| The request or its answer is lost | The mark stays, and the request is sent again. |
| A request given up on arrives after a newer one | The account refuses it: a request names the account revision it was made for, and any accepted lock moves the revision on. |
| Another computer replaced the person's code | This computer takes the new code when it next reads the account. |

The person's code reaches a vault as a public half. It may come only from the
code itself, typed on this computer, or from a record sealed with the account
key, which only the person's approved computers hold. A public half in the
cloud's own words is never used: whoever sent it could then open the vault.

## Bounded rule model

`AccountFollowsTheCode` says that whenever the account is locked to another code
than this vault, the mark is set. A request can be lost, answered into silence,
or arrive after the vault gave up on it. The model does not cover another
computer changing the person's code at the same moment.
