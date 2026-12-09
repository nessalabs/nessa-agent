---
id: sdk-save-takeover
title: Take over a save its writer left open
kind: statechart
status: implemented
parent: sdk
summary: A conversation's save is several facts, and a writer can die between
  them. The next writer of that conversation raises the store fence, replays the
  stream and completes the sealed units of a save left open, so the chat reads
  again and the old writer can add nothing more.
sources:
  - docs/state/tla/services/sdk/SaveTakeover.tla
  - crates/nessa-sdk/src/infrastructure/session_storage/record_writer.rs
  - crates/nessa-sdk/src/infrastructure/session_storage/save_group.rs
  - crates/nessa-sdk/src/infrastructure/session_storage/record.rs
  - crates/nessa-server/src/composition/leader.rs
  - verification/eval/enterprise/stories/pair-leader-kill-mid-save.ts
diagramLinks: {}
model:
  spec: tla/services/sdk/SaveTakeover.tla
  config: tla/services/sdk/SaveTakeover.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T22:24:11.367Z
  config: tla/services/sdk/SaveTakeover.cfg
  modelDigest: 8d0c88cf3b854d677becde13bfc107f715bbb1d6955d1cce21a0b5eb96c97183
  states: 115
  held:
    - TypeOK
    - LineageHolds
    - ReadableAfterTakeover
    - OneWriterPerSave
    - OldFencedOut
  broke: []
  unchecked: []
---
# Take over a save its writer left open

A save is a run of facts in the conversation's record stream: its units, then
one completion that publishes them together
([semantic record writer](../../../design/semantic-record-writer.md)). A large
save spans several store commits, so a writer that dies, or a leader that is
killed, can leave units without their completion. Until now that save stayed
open for good: only its original caller could finish it, that caller died with
the writer, and every later opening refused the chat as unresolved.

The writer that opens the conversation next is the save's new owner. One
writer holds a conversation at a time: inside a process the lease reservation
says so, across processes and replicas the leader term and its store fence do.
So a save that a fresh replay finds open belongs to a writer that is gone, and
nobody else will ever finish it. Nothing about the takeover is kept outside
the stream: the takeover's completion is an ordinary completion in the stream, the one authority, so the save afterwards is a completed prefix like any other: a caller that still holds its binding can only extend it with an exact retry whose units match the durable ones (O6), and every new save starts from the takeover's completion.

Opening a conversation with an open save now writes, so it needs a store that
accepts writes. While the store refuses appends, or the opener's term is
deposed, the open fails with the store's error and appends nothing; the next
open tries again.

## Who owns what

| Fact | Owner | Rule |
| --- | --- | --- |
| Which writer may append | the record store's fence, raised by the leader term before any conversation opens | an append under an older term is refused (`Deposed`) |
| Which save is open, and how many units it sealed | the save lineage (`GroupProgress`), the one fold every reader uses | a completion closes its own open save at its sealed count |
| What happens to a save found open | the next writer's replay (`RecordWriter::replay` → `take_over`) | it appends a completion of the sealed units through the fenced store; nothing else records that a takeover happened |
| Where a save's own facts begin | the writer (`RecordWriter::start`), set only when a unit of a new binding is accepted or a new save starts | a retry compares only its own binding's facts, never an aborted attempt before them |
| Who is told a save published | the writer's change publisher, attached after the replay's scan | replaying old completions tells nobody; a takeover completion is published like any other |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Saving
    Saving --> Saving: a unit seals
    Saving --> Published: the writer completes its save
    Saving --> Open: the writer dies or is cut inside a unit
    Open --> Fenced: the next leader raises the store fence
    Fenced --> Replayed: the next writer replays the stream
    Replayed --> Published: it completes the sealed units, or there are none
    Published --> Saving: a new save starts at the next generation
```

| Found by the replay | What the next writer does | What the chat reads |
| --- | --- | --- |
| A completed last save | nothing | the last save |
| Sealed units, no completion | appends a completion of those units | the last save, then those units |
| Sealed units and a cut unit | aborts the cut unit, completes the sealed ones | the last save, then the sealed units |
| Only a cut first unit | aborts it; nothing to complete, and the next save takes the dead writer's binding | the last save |

Completing the sealed units publishes part of the old writer's save. Each
unit is a whole decision that applied in order, and a completion of a
durable prefix is the same envelope an exact retry already accepts (design
rows O6 and O12). The turn the writer was running then reads as interrupted,
the way a restart leaves it.

## Bounded rule model

[SaveTakeover.tla](../../tla/services/sdk/SaveTakeover.tla) runs an older
writer through a two-unit save that may die or be cut at any step, against a
newer writer that raises the fence, replays, takes over and saves on its own.
It checks that every reader accepts the stream (`LineageHolds`), that once the
newer writer took over no save but its own is open (`ReadableAfterTakeover`),
that a save's units come from one writer (`OneWriterPerSave`), and that the
older writer writes nothing after the newer one starts (`OldFencedOut`). The
older writer may also complete a prefix and extend it in the same generation,
so a takeover of an extension is checked too, and every save names the
position it follows, as the code's binding base does.

Negative controls in `scripts/state-docs/probes/save-takeover.mjs` leave the
open save as it is, replay before raising the fence, complete the cut unit as
well, start the new save in the old save's generation, and start it from the
position before the takeover. Each breaks its rule.

## Where it is tested

- `crates/nessa-sdk/src/infrastructure/session_storage/record.rs`: a reopened
  conversation whose save was left open reads its sealed units as published,
  a second opening finds nothing open, the original exact retry extends the
  completed prefix, and a later
  reopen tells no watcher.
- `crates/nessa-sdk/tests/infrastructure/session_storage/`: a killed child's
  cut unit leaves nothing open; a completed prefix with a sealed extension is
  completed by the next opening, which notifies watchers.
- `crates/nessa-sdk/tests/application/agent_execution/agents/initialization.rs`:
  the next opening completes `prepare`'s sealed unit, and fails while the store
  refuses appends.
- The eval story LEAD-001 `kills-mid-save-leave-every-chat-readable`: the leader is killed while six
  chats save, and the next leader reads every chat within 20 s.
