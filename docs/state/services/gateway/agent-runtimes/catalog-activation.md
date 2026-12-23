---
id: gateway-catalog-activation
title: Which signed catalog revision a gateway runs (later phase)
kind: statechart
status: proposed
summary: "A gateway runs the newest catalog revision of its own schema that it
  can trust, compiled in or fetched and verified with the catalog key, and never
  goes back while the same build runs. Each schema has its own asset and
  watermark, so a downgraded app is not stuck. An unreadable state.json is never
  reset; the gateway serves its baseline and refuses remote bundles until the
  file is readable again."
parent: gateway
sources:
  - crates/nessa-host-release/src/lib.rs
  - crates/nessa-gateway-machines/src/workspaces/infrastructure/box_release.rs
  - crates/nessa-local-storage/src/lib.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CatalogActivation.tla
  config: tla/services/gateway/CatalogActivation.cfg
  steps:
    Init: A schema-2 build starts on its compiled revision 2.
    Fetch: The asset of this build's schema is fetched; only a good, trusted, newer
      one is stored.
    Activate: The catalog service publishes the newest trusted revision it has.
    Corrupt: state.json stops parsing.
    Repair: state.json is readable again.
    Crash: The gateway stops.
    AppUpdate: Another build (older schema, or another catalog key) is installed
      while stopped.
    Start: A readable state is re-checked against this build's key; an unreadable
      one leaves the gateway on its baseline with remote off.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:49.829Z
  config: tla/services/gateway/CatalogActivation.cfg
  modelDigest: b9100935ef45710b787cb612fddde0e43e33152bbe8367dc27f049fd596b8ed2
  states: 295
  held:
    - TypeOK
    - CacheOnlyGood
    - CacheTrustedWhenUp
    - WatermarkCoversCache
    - UnreadableStateServesBaseline
    - OwnSchemaNeverStuck
    - WatermarkNeverDecreases
    - ActiveNeverDecreasesWhileUp
    - ActiveNeverDecreasesAcrossRestart
    - ActiveConverges
  broke: []
  unchecked: []
---
# Which signed catalog revision a gateway runs

Related: [One catalog snapshot for every reader](catalog-snapshot.md).

This is the later phase P1-C2. Its key, signed `kind`, per-schema assets, no
expiry and the unreadable-state rule are owned by
[contract C6](https://github.com/nessalabs/nessa-agent/issues/2109). Nothing
here is built until a release channel is published.

```mermaid card=lifecycle title="Catalog revision"
stateDiagram-v2
    [*] --> Baseline: start, nothing newer stored for this schema
    [*] --> Remote: start, stored bundle of this schema trusted and newer
    [*] --> BaselineRemoteOff: start, state.json unreadable
    Baseline --> Checking: fetch answers
    Remote --> Checking: fetch answers
    Checking --> Stored: catalog key, kind, schema, members ok and revision above this schema's watermark
    Checking --> Baseline: refused [running on baseline]
    Checking --> Remote: refused [running on a fetched revision]
    Stored --> Remote: publish (new SnapshotId)
    BaselineRemoteOff --> BaselineRemoteOff: no fetch / report state_unreadable
    class Baseline working
    class Remote working
    class Checking waiting
    class Stored waiting
    class BaselineRemoteOff uncertain
```

## Checking a fetched bundle

Refused, nothing changes, when: the minisign signature does not verify with
the catalog key compiled into this build; the signed document's `kind` is not
`nessa-catalog`; its `schema` is not the one this build reads (it fetched its
own asset `catalog-v<schema>.json`, so a mismatch is a publisher error); a
member or the merged snapshot fails validation; its revision is not above this
schema's watermark and the baseline. A late answer is refused by the same
comparison.

## Stored

`<namespace>/catalog/state.json` holds `{watermarks: {"<schema>": rev},
remote: {"<schema>": asset}}`, written with `persist_beneath` +
`sync_directory` and audited before the publish. The accepted override is a
separate file, so a bad write of one never loses the other.

## Unreadable state

A `state.json` that does not parse is never reset to watermark 0. The gateway
serves baseline + override, reports `state_unreadable`, and does not fetch
until a start finds the file readable again (repaired by a person or restored
from its copy). Deleting the file by hand is the machine owner's choice and
does reset: the watermark defends against network replay, not against the
person who owns the disk.

## Rules

| Rule | Kind | Meaning |
|---|---|---|
| CacheOnlyGood | invariant | A stored bundle verified and is of the schema it is stored under. |
| CacheTrustedWhenUp | invariant | While running on stored state, the stored bundle's key is one this build trusts. |
| WatermarkCoversCache | invariant | Each schema's watermark is at least its stored revision. |
| UnreadableStateServesBaseline | invariant | A gateway that started on an unreadable state runs its baseline. |
| OwnSchemaNeverStuck | invariant | A good, trusted bundle of this build's schema, newer than everything stored for that schema and than the baseline, is never refused (after a downgrade too). |
| WatermarkNeverDecreases | step | No schema's watermark goes down, across restarts, builds and unreadable state. |
| ActiveNeverDecreasesWhileUp | step | While running, the revision never goes down. |
| ActiveNeverDecreasesAcrossRestart | step | A restart on the same build with a readable state starts on at least the revision it last ran. |
| ActiveConverges | liveness | The running revision reaches the newest trusted one stored. |

A step rule compares each step with the one before it. The model checks it as
an invariant: every action adds the rule's name to `slips` when its step
breaks the rule, so the checker reports the break by name.
