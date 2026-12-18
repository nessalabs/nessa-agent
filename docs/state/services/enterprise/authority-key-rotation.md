---
id: enterprise-authority-key-rotation
title: "Rotate the key the enterprise authority signs views with"
kind: statechart
status: proposed
parent: enterprise
summary: "The authority keeps its view signing key and its newest rotations in
  one reserved keyring, written by compare-and-set under the deployment fence,
  and every view carries the kept rotations. An organization follows a rotation
  only when the key it names as the old one signed it and that key is pinned,
  remembers every key it left, and is told it fell behind only by a signed,
  linked chain that names none of its keys; a late honest view or a forgery is
  just dropped."
sources:
  - docs/state/tla/services/enterprise/AuthorityKeyRotation.tla
  - docs/design/enterprise-layer/contracts.md
  - crates/nessa-secrets/src/application/rotating.rs
  - crates/nessa-enterprise/src/infrastructure/signer/mod.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/AuthorityKeyRotation.tla
  config: tla/services/enterprise/AuthorityKeyRotation.cfg
  steps:
    Init: "The keyring holds the first key and no rotations; X pinned that key when
      it joined."
    Read: "A replica reads the keyring and the key it holds."
    Rotate: "The replica makes the next key, signs a rotation from the key it read
      to the new one, and writes the keyring back, keeping the newest rotations,
      if nobody rotated since and its epoch still holds."
    Moved: "The keyring moved or the fence rose since the read; nothing is written."
    Lead: "A replica takes the lease and the fence rises to its epoch."
    DeliverCurrent: "X receives the authority's current view and its kept rotations."
    DeliverOld: "A view the authority signed earlier reaches X late."
    DeliverForged: "The attacker sends a view with no chain, a view with one
      rotation to its key signed by a key it holds, or a chain of its own two
      keys."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T10:38:43.784Z
  config: tla/services/enterprise/AuthorityKeyRotation.cfg
  modelDigest: dff042709afe0c96110d84bddfd423af6f4d958db5ddcf080f13dcdcf2372534
  states: 1092
  held:
    - TypeOK
    - PinnedOnlyHonest
    - OneKeyPerGeneration
    - DeposedNeverRotates
    - ChainLinked
    - CurrentViewNeverUnknown
    - GapOnlyPastTheChain
    - OldViewNeverBehind
    - Witness
  broke: []
  unchecked: []
---
# Rotate the key the enterprise authority signs views with

An organization decides from its view, a copy of enterprise facts the
authority signs. It pinned the authority's key when it joined. The authority
has to be able to change that key without asking every organization to join
again.

This page owns which key an organization pins: the authority's keyring, the
chain of rotations every view carries, and how an organization follows it.
Revision order and the view's age belong to
[Keep an organization's copy of enterprise facts current](view.md), which
keeps one key. Who rotated the key, and when, is
[Record every rotation of the authority's key, with who asked](authority-rotation-audit.md).

## Who owns what

- **The deployment secret store** owns the keyring: the current private key
  and the newest rotations, oldest first. It is a reserved subject: no caller
  of the store can read, write or remove it, and only the rotating signer in
  `nessa-secrets` writes it, by compare-and-set on its revision under the
  deployment fence.
- **The organization's view cache** owns the key it pins and every key it
  rotated away from.

## One rotation

```mermaid
stateDiagram-v2
    [*] --> Read
    Read --> Rotated: next key, rotation from the key read / keyring unchanged, epoch holds
    Read --> Moved: keyring moved or fence rose / nothing written
    Rotated --> Delivered: every view carries the kept rotations
    Delivered --> Applied: chain reaches the view's key from the pinned key
    Delivered --> Behind: checked, linked chain names no key X knows / re-pin by joining
    Delivered --> Dropped: late, forged or altered
```

A rotation names the key it replaces and the one new key, and is signed by
the key it replaces, under its own signing domain
(`nessa-enterprise-rotation/v1`, apart from views'
`nessa-enterprise-view/v1`). Each new key is made fresh, so a key that was
replaced never appears again. X follows a rotation only from the key it pins
to a key it never pinned, and remembers the key it left, so an old rotation
or an old view signed by a replaced key is dropped.

"Behind" is a diagnosis, not trust: a chain of the attacker's own keys also
reads as behind. X never pins a key from it; it pins the current key again
only through an authenticated join.

## Rules

- `PinnedOnlyHonest`: X only ever pins a key the authority made, and never one
  it dropped.
- `OneKeyPerGeneration`: the keyring never holds two keys for one generation.
- `DeposedNeverRotates`: a replica that lost the fence never changes the keyring.
- `ChainLinked`: the kept rotations are one unbroken chain ending at the current key.
- `CurrentViewNeverUnknown`: the authority's current view is never mistaken
  for a forgery.
- `GapOnlyPastTheChain`: an honest view says X fell behind only when X is
  more rotations behind than the chain keeps.
- `OldViewNeverBehind`: an older honest view arriving late is dropped, never
  read as behind.

## What the model shows

- **The keyring is written by compare-and-set.** Two replicas rotating from
  one keyring would otherwise make two keys for one generation, and an
  organization could follow either.
- **The fence guards the write.** A replica that lost the lease would
  otherwise rotate a keyring a newer leader already owns.
- **Only a rotation its `from` signed counts.** Otherwise one forged rotation
  hands the organization to the attacker.
- **Dropped keys are remembered.** Without them, a late view from before a
  rotation looks like an organization that fell behind.

## Bounded rule model

Two replicas, keys up to generation 3, one kept rotation (the code keeps
`MAX_KEPT_ROTATIONS`), one lease change, one organization that receives
views when it likes, in any order and more than once. The attacker holds
every key X dropped and two keys of its own: it sends views with no chain, a
rotation to its key signed by any key it holds, and a chain of its own two
keys. The signature is abstract; the Rust tests check the Ed25519
signatures, one altered input per check, and the canonical bytes against the
protocol vectors.

## Negative controls and witnesses

`scripts/state-docs/probes/authority-key-rotation.mjs` turns off one guard at
a time.

| Probe | Expected to break |
| --- | --- |
| Write the keyring without checking it moved | `OneKeyPerGeneration` |
| Let a deposed replica write the keyring | `DeposedNeverRotates` |
| Follow a rotation whoever signed it | `PinnedOnlyHonest` |
| Forget the dropped keys when judging behind | `OldViewNeverBehind` |
| Read a view past the kept chain as an unknown key | `CurrentViewNeverUnknown` |
| Witness: the organization follows the chain to the newest key | `Witness` |
| Witness: an organization past the kept chain is told so | `Witness` |
| Witness: a forged view is dropped after a rotation | `Witness` |
| Witness: a chain of the attacker's own keys reads as behind and pins nothing | `Witness` |
| Witness: an older honest view arriving late is dropped | `Witness` |
