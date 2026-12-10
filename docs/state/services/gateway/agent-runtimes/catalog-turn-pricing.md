---
id: gateway-catalog-turn-pricing
title: A turn is priced with the snapshot it started on
kind: statechart
status: proposed
summary: "A turn holds the snapshot it was admitted under, and the egress prices
  every request of that turn with that snapshot's price table, so a model added
  or removed by an override never leaves a running turn unpriced. A catalog
  change never changes a conversation's restoration fingerprint."
parent: gateway
sources:
  - crates/nessa-model-egress/src/application/proxy.rs
  - crates/nessa-server/src/composition/egress.rs
  - crates/nessa-sdk/src/infrastructure/acp/sessions/identity.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/CatalogTurnPricing.tla
  config: tla/services/gateway/CatalogTurnPricing.cfg
  steps:
    Init: The egress runs in-process or standalone; snapshot 1 lists m1.
    Publish: The gateway publishes the next snapshot (adds m2; then removes it and
      lowers a ceiling).
    WriteFile: The gateway writes the current price table to its digest file.
    DropFile: The gateway removes a digest file no live turn names.
    TurnStart: A turn whose price file is written starts on a model the current
      snapshot lists and is stamped with that table's digest.
    FirstRequest: The egress prices the turn's first request with the turn's table.
    LaterRequest: Later requests of the turn use the table already held.
    TurnEnd: The turn ends; the egress releases the table.
    Restore: A saved conversation is restored and its fingerprint compared.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-10T05:17:51.743Z
  config: tla/services/gateway/CatalogTurnPricing.cfg
  modelDigest: 6a462cb1b08e68e1e27a06b1ad477345f6376a3041bd1bff252b4c867b4ec682
  states: 166
  held:
    - TypeOK
    - EgressCoversTurn
    - FingerprintIgnoresCatalog
    - StampedDigestReadable
    - EgressHoldsForTurn
  broke: []
  unchecked: []
---
# A turn is priced with the snapshot it started on

Related: [One catalog snapshot for every reader](catalog-snapshot.md).

```mermaid card=lifecycle title="Turn and its price table"
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: admit [model in current snapshot] / hold snapshot
    Running --> Priced: first request [egress has the turn's table] / hold table
    Running --> Running: first request [digest file unreadable] / refuse, retryable
    Priced --> Priced: later request / same table
    Priced --> Idle: turn ends / release
    Running --> Idle: turn ends
    class Idle waiting
    class Running working
    class Priced working
```

In-process, the turn hands its `Arc<CatalogSnapshot>` to the egress with the
turn token, so the egress prices with exactly that snapshot. The standalone
`nessa egress serve` is another process with no link to the gateway: it
shares only the namespace's ledger and secrets store, and the per-process
`SnapshotId` means nothing to it. So the turn token names the price table by
its content digest (sha256 of the merged price rows), and the table is
handed over as a file (contract N8):

1. Before it stamps a turn, the gateway writes the table to
   `<namespace>/catalog/prices/<digest>.json` (private temp file, then
   persist beneath the namespace). A turn is stamped only with a digest whose
   file is written.
2. The gateway keeps every digest file a live turn names. It removes a file
   only when no live turn names it and it is not the current table's.
3. The egress reads the table by digest and holds it for the rest of the
   turn. It never re-reads `accepted-override.json` or rebuilds a snapshot of
   its own. A digest file it cannot read refuses the request with a
   retryable reason; a request is never forwarded unpriced.

The restoration fingerprint hashes the operator's configured values only. A
catalog ceiling below a configured limit is a `model_unavailable` at the next
provider build, never a fingerprint change.

## Rules

| Rule | Kind | Meaning |
|---|---|---|
| EgressCoversTurn | invariant | Whenever the egress has priced a running turn, the turn's model is in the table it used. |
| EgressHoldsForTurn | step | The table a turn is priced with does not change until the turn ends. |
| FingerprintIgnoresCatalog | invariant | Restoring a conversation never fails because a snapshot changed. |
| StampedDigestReadable | invariant | While a turn runs, the price file its digest names exists. |

A step rule compares each step with the one before it. The model checks it as
an invariant: every action adds the rule's name to `slips` when its step
breaks the rule, so the checker reports the break by name.

Bounds: one turn at a time, three snapshots, two publishes, the egress in
either mode. The standalone egress reading a file that exists is assumed to
succeed; file corruption is not modelled.

