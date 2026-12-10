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
sourceRevision: "35308625d4e0c13767b3447406d2b7e3eea910d0"
sources:
  - crates/nessa-model-egress/src/application/proxy.rs
  - crates/nessa-model-egress/src/application/prices.rs
  - crates/nessa-catalog/src/infrastructure/prices.rs
  - crates/nessa-conversation/src/application/team_turn.rs
  - crates/nessa-conversation/src/application/service/team_profiles.rs
  - crates/nessa-gateway/src/sandbox_runner/mints.rs
  - crates/nessa-server/src/composition/catalog.rs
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

The egress is an HTTP server, in the gateway's process (local team chats) or
in its own (`nessa egress serve`, beside a sandbox provider). Either way it
sees only the turn token, and the per-process `SnapshotId` means nothing to a
second process. So a team turn's facts (`TurnFactsRecord.prices`) and the
token minted from them (`TurnTokenClaims.prices`) name the price table by
its content digest, the sha256 of the merged price book, and the table is
handed over as a file (contract N8). Both egress modes read it the same way,
through `PriceFiles`, the one `PriceSource`:

1. Before it stamps a turn, the gateway (`TurnPriceStamps`, called from the
   team turn's facts) takes the current snapshot once, checks that its
   table prices the turn's model (the model's `TurnStart` guard; a turn on a
   model it does not price is refused `model_unavailable`), and writes that
   table to `<namespace>/catalog/prices/<digest>.json` (private temp file,
   then persist beneath the namespace, then sync the directory). A turn is
   stamped only with a digest whose file is written; a write that fails
   refuses the turn.
2. The gateway never removes a digest file, so every file a live turn names
   stays (the model's `DropFile` step is never taken). One file is written
   per distinct price book a turn has started on.
3. The egress reads the table by digest, checks the bytes hash to that
   digest, and keeps the last eight tables it read. The digest names the
   content, so every request of the turn is priced with the same table. It
   never re-reads `accepted-override.json` or rebuilds a snapshot of its
   own. A digest file it cannot read (missing, altered, unparseable) refuses
   the request with `nessa_prices_pending` (503, retryable) before anything
   is forwarded or ledgered; a request is never forwarded unpriced.

The restoration fingerprint hashes the operator's configured values only. A
catalog ceiling below a configured limit is a `model_unavailable` at the next
provider build, never a fingerprint change.

## Rules

| Rule | Kind | Meaning | Evidence |
|---|---|---|---|
| EgressCoversTurn | invariant | Whenever the egress has priced a running turn, the turn's model is in the table it used. | `spec_catalog_008_a_turn_on_a_model_the_current_table_does_not_price_is_never_stamped`, `spec_catalog_008_egress_prices_follow_the_catalog`, eval `egress-prices-follow-the-catalog` |
| EgressHoldsForTurn | step | The table a turn is priced with does not change until the turn ends. | `spec_catalog_008_a_turn_keeps_the_table_it_was_first_priced_with`, eval `egress-prices-follow-the-catalog` (model removed mid-turn) |
| FingerprintIgnoresCatalog | invariant | Restoring a conversation never fails because a snapshot changed. | `spec_catalog_009_fingerprint_inputs` |
| StampedDigestReadable | invariant | While a turn runs, the price file its digest names exists. | `spec_catalog_015_stamped_digest_kept` |

A table the egress cannot read is refused, never priced as unpriced:
`a_digest_with_no_readable_table_is_pending_never_unpriced` and
`spec_catalog_008_a_turn_whose_price_table_cannot_be_read_is_refused_and_never_forwarded`.

A step rule compares each step with the one before it. The model checks it as
an invariant: every action adds the rule's name to `slips` when its step
breaks the rule, so the checker reports the break by name.

Bounds: one turn at a time, three snapshots, two publishes, the egress in
either mode. The standalone egress reading a file that exists is assumed to
succeed; file corruption is not modelled.

