---
id: sync-failure
title: Failure and retry
kind: guide
status: mixed
summary: Which sync failures keep the copy, which drop the connection, and who is allowed to try again.
parent: sync
sourceRevision: "9309b6d3f9c775090b8de84f9dbedd744dba2e38"
sources:
  - crates/nessa-client-core/src/read_only_sync/application/driver.rs
  - crates/nessa-client-core/src/read_only_sync/application/follow.rs
  - crates/nessa-client-core/src/read_only_sync/application/device.rs
  - crates/nessa-client-core/src/read_only_sync/infrastructure/gateway/session.rs
  - crates/nessa-client-core/src/retained.rs
  - crates/nessa-client-core/src/retained/carrier/grant_backfill.rs
  - crates/nessa-client-core/src/read_only_sync/infrastructure/cache/grants.rs
  - crates/nessa-peer-gateways/src/infrastructure/poller.rs
  - crates/nessa-client-core/src/read_only_sync/infrastructure/measure.rs
diagramLinks: {}
---

# Failure and retry

A failed pass keeps every page whose store commit succeeded and stops the in-memory pass. The library documents that contract on `step`: a failure leaves `Pass.next` unchanged, and after an uncertain commit the host discards the pass and calls `begin_pass`. Nothing in `nessa-sync` sleeps, subscribes, or tries again.

This repository adds a few bounded retries around that contract. Everything else waits for a later explicit command, a later follow trigger, or the peer poller's next scheduled read.

```mermaid
stateDiagram-v2
    [*] --> Running: Host calls begin_pass
    Running --> Saved: A page commit succeeds
    Saved --> Running: Page budget remains and the pass is open
    Saved --> Finished: Position reached the captured head
    Running --> Preparing: Gateway says the source is preparing
    Preparing --> Running: Attempt is below the bound of 4
    Preparing --> Ended: Fourth preparing answer
    Running --> Unknown: Any other source, validation, or store error
    Unknown --> [*]: Freshness marked unknown, committed pages kept
    Finished --> [*]: observe_head records the captured head
    Ended --> [*]
```

## What the driver does on an error

`run_records` runs `begin_pass` and then `step` inside one closure. The first error returns `RecordDriverError`. The closure's `Err` path calls `mark_unknown` on the cache. If that second call also fails, `freshness_failure` carries it. `captured_check` still reports the head and the clock time when `begin_pass` had already captured a target.

`run_catalogue` returns the `CatalogueError` directly. It has no `mark_unknown` twin in the driver. Catalogue progress stays at the last `apply_page` that committed.

Page budget is a normal stop, not an error. `complete: false` means the caller may invoke the driver again. The next `begin_pass` loads `downloaded` and continues.

## Preparing is the automatic record retry

`follow::discover` and the follow loop treat `RecordReadErrorCode::SourcePreparing` as retryable on the same session. `PREPARING_ATTEMPTS` is 4, counting the first answer. Further preparing answers warn with limit `client.preparing_attempts` and end the run. The module comment says the gateway keeps preparation progress between those attempts.

`keeps_connection` in `session.rs` keeps the socket for `SourcePreparing`, `WrongOwner`, any `GatewayError::Subscription`, and a held-file `TemporarilyUnavailable`. Other gateway errors take the socket (`fail` drops it). A dropped socket is not reopened inside the pass. The next command or poll connects again.

`GatewayError::TimedOut` while `follow` is waiting for a view ends the loop as `Idle`. That idle end is `clean`: the owner treats it as a finished bound, not a failed copy. Timeouts during the pass itself are failures.

The example CLI's cancellation flag stays false. There is no cancel path in that standalone command. Retained reads honor a stop flag; a read that saves nothing and then runs out of budget is a failure, and a read that saved something and runs out of budget ends incomplete.

## Deadlines

Each `GatewayConnection::run` arms one absolute deadline from the moment that operation begins. The read-only composition builds that budget with `GatewayPolicy::new(5000, PASSIVE_MIN_REQUEST_TIMEOUT_MS, 16)`. `PASSIVE_MIN_REQUEST_TIMEOUT_MS` is 45000. Discovery and the driver are separate `run` calls, so each gets its own budget. A long catalogue or record walk can therefore outlive a single 45 second window by using several operations, and it can also stop mid-pass when one operation's clock expires. Confirmed pages remain the resume point.

## Enrollment, offline, and reset

`application/device.rs` keeps the cache when authentication is refused. Terminal enrollment is the path that purges the receiver before the credential is removed. An ordinary offline close leaves the SQLite rows.

`ResetRequired` from the retained reader means the scope or the head is incompatible with the replica. The peer poller, on `ResetRequired` or `CacheDamaged`, empties that peer's cache and reads once more in the same turn. `CacheUncertain` does not take that branch. It is reported as an unread failure and waits for a later cadence. That later read calls `run_records` again, which starts at `begin_pass` and loads the durable checkpoint.

`CacheError::Uncertain` is how the cache reports a SQLite commit whose outcome it will not claim. The matching library error is `StoreError::Uncertain`. Retrying `step` on the same `Pass` after that error is outside the contract. The driver returns instead.

## Reconnect a focused peer

When the connection drops after a focused shared conversation has synced, the
peer poller marks the peer unreachable and can try after 200–300 ms. If that
attempt cannot reach pinned status, the poller can make up to five more early
attempts. Each is due 500–750 ms after the preceding miss ends. The original
retry remains due 3–4.5 s after the drop under the default cadence, with its
same failure count.

Each early attempt checks the current enrollment and requires a focused chat
when it takes the turn. A connection in setup can run until the original retry
is due. A read slot and the peer's turn govern when a new attempt can start,
so slow or queued attempts can use the time for later ones. After status
returns Active, a later read failure keeps the original retry. A completed
snapshot lets the follow stay active. An authenticated refusal or terminal
enrollment follows the regular refusal or enrollment path.

When the returning peer has a focused transcript with a saved checkpoint and
grant, it checks the catalogue's scope and head, then asks for up to four
transcript pages on that authenticated connection. Each fetch asks for
current record access. Before saving, the retained writer checks the same
grant and checkpoint under the current read and view lifetimes. A
conversation-specific refusal that leaves the connection up ends this early
copy and lets the catalogue refresh finish on that connection. The normal
walk resumes at durable record positions, and grant replay advances its own
cursor. If a focused write fails for lack of space or another storage error,
a later catalogue disconnect or read deadline preserves that failure and any
pages already saved.

The source checkpoint covers peer retry admission, pinned status, the
bounded transcript recovery, and the handoff to the catalogue and grant
follow. [Peer read cadence](../../../design/auth/peer-gateways.md#reading-a-peer)

## A peer is interrupted while copying a newly shared conversation

An enrolled peer that has already synced can keep following grant updates and
the selected conversation while the Product worker fetches the new history. The
worker fetches one page at a time. The retained writer checks the grant and the
exact saved transcript checkpoint before a page can reach SQLite.

A stopped or disconnected follower reconnects from its last committed grant
cursor. It can reuse committed record pages for the replayed grant. A newer
frame can continue a copy for the same grant revision in the same incarnation.
A frame that revokes the grant also removes any saved transcript prefix, even
while its grant row is still waiting to be committed. The retained writer
ignores a reply for work replaced by a different grant. Once the current frame's
copies reach their record heads, the writer saves the grant rows with their
cursor. [Retained follow scheduling](../../../../design/features/gateway/retained-follow-scheduling.md)

This source checkpoint covers the retained grant control, record receipt, stop,
withdrawal, and replay paths. The existing driver diagram still describes one
record pass. It does not depict grant subscription or worker scheduling.

## What does not retry

| Outcome | Next action in this repository |
| --- | --- |
| `Denied`, `Unverifiable`, `WrongAccessScope` | The pass stops. Follow may ask pinned enrollment status again when `asks_status` says so. The cache is not purged for an ordinary refusal. |
| `IdentityChanged`, scope mismatch, head behind checkpoint | Retained read returns `ResetRequired`. The example command surfaces the error. No automatic scope rewrite. |
| `Stale` or `ConflictingRecord` | The transaction does not commit the new plan. A later explicit pass can load the winner and continue, or conflict again. |
| `Fenced` | The receiver stays fenced. The page is refused. |
| Validation errors (`EmptyPage`, `Noncontiguous`, `WrongRequest`, bounds) | The pass stops. The source page is not written. |
| `LinkSchedule` / `run_quantum` | Used by `measure.rs` and link tests. `follow` and the poller do not call it, so a weak link has no separate paced retry. |

Grant frames queued on the session are capped (`QUEUED_GRANT_FRAMES` 8, `QUEUED_GRANT_BYTES` 512 KiB). Overflow closes the connection. The follow comment says the next attempt retries from the committed grant cursor rather than inventing the dropped frame. View parking keeps at most `QUEUED_VIEWS` (4) and drops the oldest.

## Open questions

- The poller reschedules `CacheUncertain` instead of reloading in the same turn. The next `begin_pass` is the recovery the library asks for. How long the peer stays on backoff after an uncertain commit depends on the poller's failure pace, which this page did not time.
- Held-file `TemporarilyUnavailable` keeps the record session's socket because `busy` shares `keeps_connection`. That coupling is visible in `session.rs`. Whether a held-file busy answer can prolong a record follow that should have dropped is an open question; the match is unconditional.

## Further reading

[Follow loop](../../../../crates/nessa-client-core/src/read_only_sync/application/follow.rs) · [Session retention](../../../../crates/nessa-client-core/src/read_only_sync/infrastructure/gateway/session.rs) · [Peer poller](../../../../crates/nessa-peer-gateways/src/infrastructure/poller.rs)
