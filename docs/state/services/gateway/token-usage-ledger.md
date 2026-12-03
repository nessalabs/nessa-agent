---
id: gateway-token-usage-ledger
title: Count a turn's tokens once, for the owner it ran for
kind: statechart
status: implemented
parent: gateway
summary: The counts a prompt result carries are saved with the turn's
  settlement, then written to the owner's token-usage ledger keyed by the turn,
  so a retried settle or a catch-up after a restart never counts a turn twice
  and a turn's counts are never lost or estimated.
sources:
  - docs/state/tla/services/gateway/TokenUsageLedger.tla
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/application/agent_execution/providers/reports.rs
  - crates/nessa-sdk/src/infrastructure/session_storage/snapshot/settlement.rs
  - crates/nessa-conversation/src/application/ports.rs
  - crates/nessa-conversation/src/application/service/usage_ledger.rs
  - crates/nessa-conversation/src/infrastructure/store/usage_ledger.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/resumption.rs
  - crates/nessa-conversation/src/infrastructure/schema.sql
diagramLinks: {}
model:
  spec: tla/services/gateway/TokenUsageLedger.tla
  config: tla/services/gateway/TokenUsageLedger.cfg
  steps:
    Init: No turn has started, the ledger is empty and the gateway is up.
    Start: The unfinished mark is written, then the agent is given the turn.
    Settle: The SDK saves the settlement once, with the prompt result's counts or
      with none.
    Watch: The turn's watcher writes its row when the receipt settles.
    Retry: A retried submission finds the receipt settled and writes again.
    CatchUp: Before the mark is cleared, every settled turn is written.
    ClearMark: The mark is cleared only once every saved count has its row.
    Transfer: Phase 4's owner transfer moves a conversation only once every saved
      count has its row.
    Crash: The gateway stops and loses its watchers.
    Restart: The gateway starts again; the mark sends it back to the history.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T22:52:52.000Z
  config: tla/services/gateway/TokenUsageLedger.cfg
  modelDigest: 7a97f94de2c6f3b408538c7afc7ddc3c836fed7a5c929fecafbf8b5aa0e1ee1a
  states: 586
  held:
    - TypeOK
    - OneRowPerTurn
    - NoEstimate
    - NoLostUsage
    - OwnerAsItWas
  broke: []
  unchecked: []
---
# Count a turn's tokens once, for the owner it ran for

Token limits need something durable to count against. This is the ledger
they will count: one row per turn, with the organization and owner the
conversation had when the turn ran, and the input, output, reasoning and
cache-read tokens the agent's prompt result reported. It is phase 6 of
[Piece 1: an owner is not a person](https://claude.ai/artifact/T3fmUpDYU12KWpDZ8gRL68).
Traces and telemetry keep their own copies of the same figures, as before.

## Where the counts come from

The ACP prompt result is the only source. `usage_update` reports how full the
session's context is, not tokens spent, and is not read. When the prompt
result names no counts, the turn has no row: nothing is estimated. A count the
agent did not report is stored as empty, not as zero.

## Two writes, one key

The SDK saves a turn's settlement once, and the counts travel inside it, in
the provider report. So the counts are durable in the same write that settles
the turn. The conversation then writes the ledger row from that saved report.
That second write can happen more than once:

- when the turn's receipt settles,
- when a retried submission finds the same receipt already settled,
- when the gateway catches up before it clears the conversation's unfinished
  mark, which covers a gateway that stopped between the settlement and the row.

Every one of them is `INSERT ... SELECT ... ON CONFLICT DO NOTHING`, keyed by
the conversation, the execution and the prompt. The first write wins and the
rest are no-ops. The owner comes from the conversation row in the same
statement.

```mermaid
stateDiagram-v2
    [*] --> Running: mark written, agent given the turn
    Running --> Saved: settlement saved with the prompt result's counts
    Running --> NoCounts: settlement saved, the result named no counts
    Saved --> Ledgered: row written (receipt settled, retry or catch-up)
    Ledgered --> Ledgered: a later write is a no-op
    Saved --> Saved: gateway stops, the mark stays
    NoCounts --> [*]
    Ledgered --> [*]: mark cleared once nothing is owed
```

## Rules

- `OneRowPerTurn`: a retried settle or a catch-up never counts a turn twice.
- `NoEstimate`: a row exists only for counts a prompt result carried.
- `NoLostUsage`: once the unfinished mark is gone, every saved count has its row.
- `OwnerAsItWas`: a row names the owner the conversation had when the turn
  settled. Phase 4's `owner.transfer` must keep this: it moves a conversation
  only after the conversation's settled counts are written, which the model's
  `Transfer` step states as its guard.

## What it does not count

- A stopped prompt whose reply comes after the stop's grace ran out: its turn
  already settled with the deadline, so its late counts have no settlement
  to be saved in.
- A conversation deleted before its row was written: the deletion erases the
  history the catch-up would read, and its mark is dropped with it.

## Checked by

- The model above, with its negative controls.
- nessa-sdk: `a_prompt_results_counts_settle_with_its_report`,
  `a_stopped_prompts_counts_settle_with_the_stop`,
  `a_settlements_counts_are_saved_with_it`.
- nessa-conversation: `a_turns_token_usage_is_one_row_however_often_it_is_recorded`.
- The conversation stress step `tokenUsage`: a typed turn and a submission
  sent twice, each one row with the agent's counts.

## Negative controls

`scripts/state-docs/probes/token-usage-ledger.mjs` removes one guard at a time,
and each must break its rule: a plain insert with no key, a row for a
settlement with no counts, clearing the mark before the catch-up, and a
transfer that does not wait for the catch-up.
