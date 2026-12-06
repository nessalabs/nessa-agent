---
id: gateway-deployment-secrets
title: "A deployment's secrets have one current row, and one signing key"
kind: statechart
status: proposed
parent: gateway
summary: "Every secret of a deployment is one sealed row with a revision. A
  write names the revision it read and lands only at that revision and at or
  above the store's fence, so a slow writer or a deposed leader never replaces
  what it did not read. The deployment's signing key is such a row: whoever
  needs it and finds none makes one, and the one whose create landed is the key
  every replica signs with."
sources:
  - crates/nessa-secrets/src/application/store.rs
  - crates/nessa-secrets/src/application/seal.rs
  - crates/nessa-secrets/src/application/signer.rs
  - crates/nessa-secrets/src/application/wrap.rs
  - crates/nessa-secrets/src/infrastructure/sql_rows.rs
  - crates/nessa-secrets/src/infrastructure/file_wrap.rs
  - docs/design/logical-gateway/enterprise-contracts.md
sourceRevision: "0a5d2a9beaf40a9a48fcaaecc03e08a33cd211e6"
diagramLinks: {}
model:
  spec: tla/services/gateway/DeploymentSecrets.tla
  config: tla/services/gateway/DeploymentSecrets.cfg
  steps:
    Raise: "A new leader opens the store and raises its fence to its epoch before it
      reads."
    Load: "A caller reads a row: its revision and its body, or that there is none."
    Adopt: "A caller that found the signing key signs with it."
    Create: "A caller that found no row writes one, expecting none."
    Replace: "A caller writes a new body over the revision it read (a token refresh,
      a new model key)."
    Remove: "A caller removes the row at the revision it read."
    Refuse: "The store refuses a write: deposed below the fence, or stale when the
      row moved since the caller read it. A stale caller reads again."
modelCheck:
  sourceRevision: "0a5d2a9beaf40a9a48fcaaecc03e08a33cd211e6"
  checker: tlc-1.7.4
  date: 2026-12-06T08:19:22.345Z
  config: tla/services/gateway/DeploymentSecrets.cfg
  modelDigest: a90786248f4191e17218fe072ac282912f146d18ad4735783097851ff03d29bb
  states: 1200
  held:
    - TypeOK
    - NoLostUpdate
    - DeposedNeverWrites
    - OneSigner
    - Witness
  broke: []
  unchecked: []
---
# A deployment's secrets have one current row, and one signing key

A hosted gateway keeps team connector tokens, model provider keys, GitHub App
keys, the sandbox root CA key and its own signing key in one store that every
replica reaches (`SecretStore`: a fenced SQL store, Postgres when shared). A
row is addressed by scope and subject. Its body is sealed with a data key of
its own, and that data key is wrapped by the `KeyWrap` of the row's scope
class (AWS KMS when hosted, a key file on one machine).

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Loaded: Load (revision and body, or none)
    Loaded --> Idle: Adopt (sign with the stored key)
    Loaded --> Idle: Create / Replace / Remove lands
    Loaded --> Idle: Refuse (stale, read again)
    Loaded --> Out: Refuse (deposed)
```

## Rules

- `NoLostUpdate`: a write lands only over the body its writer read. The
  revision a row gets is never given again, to that row or any other, so a
  row removed and made again is not mistaken for the one read before.
- `DeposedNeverWrites`: no write lands from an epoch below the fence.
- `OneSigner`: while nobody replaces or removes the signing key, every
  caller that signs holds the stored key. A caller whose create was refused
  as stale drops the key it made and reads the stored one; a deposed caller
  stops signing.

`OneSigner` holds because nothing but the signer writes the signing key:
`SecretStore::apply` and `remove` refuse its two subjects. A deposed caller
makes no key; one that finds the key stored may still read it and sign, and
what it signs is checked like any other signature.

Rules held by types and the contract suite, not by this model:

- The key that seals a row is chosen by the row's scope alone (`KeyWraps`):
  the cell key seals cell scope and nothing else, and the organization's key
  never seals a cell-scope row. An adapter refuses a scope of the other class.
- A sealed body opens only at the address it was sealed for. The class, the
  key's principal (the organization or the cell), the scope and the subject
  are bound into the seal by the store and into the wrap by the adapter, from
  one `WrapContext`. Person and profile rows are told apart by their
  subjects; the address has no separate owner.
- The public half of the signing key is a second sealed row,
  `deployment-signer-public`, written by the signer from the key it holds
  (and written again if it is missing or differs). A process that only checks
  signatures (the model egress) reads that row through a reader that needs no
  lease. It needs the key service to open it, so someone who can write the
  database but cannot use the key service cannot put a key of their own
  there.
- A signature is over the signing domain and the body, each after its own
  length (`sign(domain, body)`), so one key serves several token kinds and no
  domain's signatures check under another.

Not defended: someone who can write the database can put back an older
sealed row at the same address (the revision is not bound into the seal),
and a reader handle refuses writes in this code but is not a database
permission; a process that must not write gets a role that cannot.

## Scenario

One caller of a leader and two callers of its successor each read the same
row. Each creates it when there is none; the successor's callers also replace
or remove it. Up to three writes land, one of them a replace or a remove.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Create`: two callers that both found no key each write theirs | `Cas` | Let a write land whatever revision the row is at | `OneSigner` |
| `Replace`: a deposed leader writes after its successor opened the store | `Fencing` | Let a write below the fence land | `DeposedNeverWrites` |
| `Replace`: a row is removed and made again while a caller holds its old revision | `Fresh` | Start a row made again at revision 1 | `NoLostUpdate` |
| `Refuse`: a caller that lost the create keeps the key it made | `AdoptStored` | Sign with the made key after a stale create | `OneSigner` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/deployment-secrets.mjs` edits the
spec in memory.

| Probe | Expected to break |
| --- | --- |
| Let a write land whatever revision the row is at | `OneSigner` |
| Let a write below the fence land | `DeposedNeverWrites` |
| Start a row made again at revision 1 | `NoLostUpdate` |
| Sign with the made key after a stale create | `OneSigner` |
| Witness: a caller loses the create and signs with the winner's key | `Witness` |
| Witness: a deposed caller is refused after its successor wrote | `Witness` |
| Witness: a replace is refused as stale | `Witness` |
