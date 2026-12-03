---
id: storage
title: Private local persistence
kind: service
status: implemented
summary: "Nessa needs to save private files and open its local database safely."
parent: nessa
sources:
  - crates/nessa-local-storage/README.md
  - crates/nessa-local-database/README.md
  - docs/design/bounded-physical-persistence.md
  - crates/nessa-sdk/src/infrastructure/session_storage/ownership.rs
  - crates/nessa-local-storage/src/physical_operation.rs
  - crates/nessa-mcp-authorization/src/infrastructure/records.rs
  - crates/nessa-mcp-authorization/src/infrastructure/audit.rs
diagramLinks:
  Owner0: "storage-database"
  Owner1: "storage-publication"
  Owner2: "storage-conversation-reset"
---

# Private local persistence

Nessa needs to save private files and open its local database safely. These pages show what is checked and what a failed operation can leave behind.

A replaced file can be visible before the final durability check succeeds. An unsupported database format is refused without automatic repair.

## Owner map

These boxes open related pages. They are parts of the system, rather than mutually exclusive runtime states.

```mermaid
flowchart TB
    Owner0["Database opening and version refusal"]
    Owner1["Private publication and acknowledgement"]
    Owner2["Conversation store reset on an older version"]
```

## Browse this area

- [Database opening and version refusal](storage-database.md)
- [Private publication and acknowledgement](storage-publication.md)
- [Conversation store reset on an older version](conversation-store-reset.md)

## Physical adapter work

This chart follows one operation of a SQLite ownership store, OAuth file records
adapter or authorization audit adapter. Shared local-storage mechanics own the
physical lifetime rule; each adapter instance owns an independent admission slot.
Its slot stays owned through blocking-pool waiting, synchronous I/O and captured
input cleanup, including when the async caller disappears. Waiting callers have
not submitted a job or cloned their borrowed large input.

Physical admission does not establish crash durability or decide coordinator and
OAuth owner state. Constructors remain synchronous. The database-opening and
private-publication pages above describe their own storage components; OAuth
sealed-file persistence keeps its existing separate publication contract.

```mermaid
stateDiagram-v2
    [*] --> WaitingSlot
    WaitingSlot --> EndedWithoutSubmission: caller cancels or admission refused
    WaitingSlot --> Admitted: slot acquired
    Admitted --> EndedWithoutSubmission: unused admission dropped
    Admitted --> Submitted: synchronous submit hands off capture
    Submitted --> Running: blocking executor starts job
    Submitted --> Submitted: worker creation refused; observer interrupted
    Submitted --> CleaningCapture: queued job discarded before start
    Running --> CleaningCapture: operation returns or contained fault
    CleaningCapture --> SlotReleased: capture cleanup finishes or contained fault
    SlotReleased --> [*]
    EndedWithoutSubmission --> [*]
    note right of Submitted
        Caller loss in Submitted, Running or CleaningCapture
        leaves the same physical job and its slot owned.
    end note
```

`Submitted` includes a job queued in the blocking pool even if submission itself
unwinds and its observer reports interruption. OS thread refusal may leave that
job owning admission until the origin later starts a worker and runs it; no
shutdown drain or bounded recovery is promised. Operation interruption
and captured-input cleanup faults still pass through cleanup before slot release.
The awaiting caller receives the adapter's conservative typed failure: SQLite
`Uncertain`, records `Unavailable`, secret publication or deletion `Unknown`, or
an audit failure. These results do not prove rollback or absence. Successful
result delivery is separate from physical release; a dropped caller receives no
result, and output destruction after the job returns is outside this slot lifetime, whether
delivered or discarded after caller loss.

A first poll without a Tokio runtime is refused before effects. Admission captures
the originating executor before waiting, so a queued future may resume on a plain
thread. Reliable progress requires that executor to remain alive. There is no
cross-instance serialization or shutdown-drain promise. Faults during the physical
operation's own guard unwind can still abort the process. Audit JSON and newline
remain separate writes, so interruption can leave a partial line.

The [ordering table](../../../design/bounded-physical-persistence.md) owns the
cases and enforcing tests. Coordinator snapshot revisions and OAuth generation,
reply and settlement decisions retain their existing application authority.

### Further reading

- [Physical persistence design and evidence](../../../design/bounded-physical-persistence.md)
- [Shared physical lifetime mechanism](../../../../crates/nessa-local-storage/src/physical_operation.rs)
- [SQLite ownership adapter](../../../../crates/nessa-sdk/src/infrastructure/session_storage/ownership.rs)
- [Actual cancellation and cleanup tests](../../../../crates/nessa-sdk/src/infrastructure/session_storage/ownership/tests.rs)

## Model coverage

Component index. This page groups independent owners; its component arrows are not a lifecycle or a model proof. Open the feature pages for exact checked scope and exclusions.
