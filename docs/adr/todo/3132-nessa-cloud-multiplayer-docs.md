# 3132. Nessa Cloud serves artifacts and multiplayer docs from multi-tenant cells

## Purpose

Establish Nessa Cloud's multi-tenant cell architecture as the primary runtime
for artifacts and real-time collaborative documents, including Enterprise
customers. This resolves the tension with single-organization gateway hosting
([1705](1705-logical-gateway-per-organization.md)) for cloud-hosted document
workloads so the system handles 1k–2k users cleanly today and scales
horizontally to 1M–2M users without rewrites.

- **Date:** 2026-12-28
- **Status:** accepted

## Context

The current artifacts and live-document stack was shaped around a single-leader
gateway per deployment (`ArtifactFiles` on local flat disk, synchronous
`Semaphore(4)` SQL adapters shared with SQLite, a hard `MAX_VERSIONS = 200`
ceiling, global unfiltered library scans with a 65,536-row facet cutoff, a
dual-truth `live_docs` / `artifacts` materialization loop, a legacy frontend
3-way block-merge fallback alongside Yjs, and a `SharedDocs` double-hop mirror
between local `LiveDocs` and blind cloud rooms).

Serving 1M–2M users on Nessa Cloud requires sharing compute and storage across
mostly-idle organizations while keeping per-organization isolation, low-latency
CRDT co-editing for humans and AI agents, and horizontal scale.

## Decision

Nessa Cloud runs artifacts and live documents in **multi-tenant cells** (one
cell for 1k–2k users today; regional cells of ~200k–400k users routed by
`organization_id` at 1M–2M users, with optional dedicated cells for Enterprise
isolation). Within each cell:

1. **Tenant-scoped Postgres and object storage:** Every artifact, checkpoint,
   comment, quota, and WAL table is keyed and indexed by `organization_id` over
   an async-native Postgres pool; blob bytes and compacted Yrs snapshots live in
   object storage (S3/R2/GCS) with DB-leased GC rather than local flat files.
2. **One CRDT source of truth:** Markdown documents use Yrs/Yjs as the sole
   editor and sync path (retiring the legacy draft/3-way block-merge stack).
   `live_doc_wal` batches updates (~200ms) and compacts to S3 snapshots;
   historical versions are lightweight checkpoint pointers with rolling
   retention instead of a hard 200-version cap or `owed`/`settle_held` loop.
3. **CRDT-native comment anchors:** Comments store Yjs `RelativePosition`
   anchors alongside quote previews so commenting remains live during typing
   without full-document disk re-scans.
4. **Stateless edge + `DocId`-sharded `DocWorker` pool:** Clients and AI agents
   sync over a native binary WebSocket speaking standard Yjs sync messages
   (retiring `DocsGetPart` chunking and `SIGNAL_LANE = 16`). Each active `DocId`
   is owned by one `DocWorker` under a distributed epoch lease, serving both
   internal and invited external collaborators via Cedar policy without a
   `SharedDocs` double-hop mirror.

## Alternatives considered

- **Isolated single-tenant gateway per team/organization:** Rejected for Nessa
  Cloud because 95%+ idle small teams destroy unit economics at 1M–2M users,
  cross-org collaboration forces double-hop room mirroring, and schema/fleet
  operations across 100k+ instances create severe operational drag.
- **Centralized Operational Transformation (OT) instead of Yrs/Yjs:** Rejected
  because Nessa already has a production-tested Yrs/Yjs CRDT core with
  persisted `WriterId` partitioning, offline IndexedDB support, and server-side
  AI agent splicing; the bottlenecks are transport, persistence, and
  single-node topology, not the CRDT algorithm.

## Consequences

- **Easier:** Horizontal scaling by adding edge pods, `DocWorker` shards, and
  regional cells; deleting four redundant subsystems (legacy Markdown draft
  merge, `owed`/`settle_held` dual versioning, `DocsGetPart` chunking, and
  cloud-to-cloud `SharedDocs` mirroring); live commenting and streaming agent
  co-editing.
- **Harder / accepted costs:** Multi-tenant query discipline (`organization_id`
  on every index and query), S3 lifecycle/lease GC, distributed `DocId` lease
  fencing, and migrating existing local/legacy drafts in phases (tracked on
  [#3132](https://github.com/nessalabs/nessa-agent/issues/3132)).
- **Watch for:** Cross-tenant noisy neighbors on shared Postgres shards (split
  into a new cell or dedicated cell when a tenant exceeds cell write budgets)
  and Yjs snapshot size growth on very long-lived documents (enforce periodic
  compaction and document byte bounds).

## Delivery progress

### Completed (Phase 0, Phase 1 storage/S3/RelPos/WAL, & Phase 2 binary-sync/leasing foundations)
- **#3137**: ADR 3132, Postgres semaphore scaling (4 -> 16), hot-path SQL indexes, bounded `LiveDocs::versioned` retries, idle `KeyKeeper::turns` pruning, linear `O(n)` chunk reassembly, `tellLost()`/`leaveTimers` fixes, bounded `createArtifactDrafts`, rAF-throttled `MutationObserver` & scroll tracking.
- **#3151** (closes #3142): Organization-scoped SQL library `walk()` and `facets()` + composite indexes (`artifacts_by_org_seq`, `artifacts_by_org_recent`).
- **#3157** (closes #3154): Batched SQL comment reply counts & windowed `ROW_NUMBER()` newest-reply previews (4 constant queries vs up to 66).
- **#3164** (closes #3160): Organization-scoped SQL `FolderWalk` + composite indexes (`folders_by_org_seq`, `folders_by_org_project_seq`).
- **#3166** (closes #3165): O(1) `ArtifactStore::version()` lookup in `version_text` & eliminated redundant `admit_comment()` calls on replies, resolves, and unanchored threads.
- **#3170** (closes #3168): Materialized `owner_quotas` & `chat_quotas` tables replacing `SUM(held)` scans, updated atomically via `QuotaBatch` in strict global lock order (`artifacts` -> `owner_quotas` -> `chat_quotas`).
- **#3173** (closes #3171): Coalesced `TickState` background tending queue with bounded `TEND_CONCURRENCY = 32` worker pool + skipping future-scheduled idle recovery slots.
- **#3175** (closes #3174): 2-level hex prefix sharding in `ArtifactFiles` with mutex-guarded ancestor fsync tracking and boundary flat-to-sharded migration.
- **#3178** (closes #3176): Documented `SIGNAL_LANE = 16` retention under the legacy chunked protocol (`LIVEDOC-014` access-revocation cutoff).
- **#3186** (closes #3184): Extended `nessa_aws::s3::S3Bucket` (`create_bucket`, `put`, `get_range`), added `crates/nessa-artifacts-s3` (`S3ArtifactBytes`), and added the 4-workload PostgreSQL 16 + Floci S3 load simulation (`crates/nessa-artifacts-s3/tests/floci_and_load.rs`).
- **#3189** (closes #3187): Yjs `RelativePosition` comment anchors (`CommentAnchor::with_relative_positions()`, `MAX_RELPOS_BYTES = 256`, SQL v5 -> v6 migration, O(1) `outdated()` skipping 4 MiB storage scans).
- **#3191** (closes #3190): Zero-I/O binary Yjs sync codec (`nessa_docs_core::binary_sync::SyncFrame`) and O(ln N) Jump Consistent Hash `doc_worker_for` + `CellRouter` (`nessa_docs_core::shard_ring`).
- **#3199** (closes #3194): `NESSA_ARTIFACT_BUCKET` / `REGION` / `PREFIX` / `ENDPOINT` configuration in `nessa-gateway-host` wired into `nessa-server::composition::artifacts::open()` (`S3ArtifactBytes` when configured, local `ArtifactFiles` otherwise).
- **#3202** (closes #3200): Distributed `DocLeases` port, validated immutable lease value objects, SQL v2 -> v3 `doc_leases` fencing table in `SqlDocLog` with strictly monotonic `epoch` preservation across `release` and `drop_doc`, and Memory/SQLite/PostgreSQL 16 contract + split-brain race tests.
- **#3205** (closes #3204): Sharded zero-delay WAL group commit in `SqlDocLog::write()` (1 shard SQLite, 4 shards Postgres, max 64 writes/tx, per-doc error isolation) + `LiveDocs::make_ready()` fast path skipping `slot.settling` when nothing is owed.
- **#3211** (closes #3208): `BinarySyncSession` and `DocHub::connect_binary()` in `nessa-gateway-cloud` bridging `SyncFrame` directly to `LiveDocs` (16 MiB payload limit covering 8 MiB docs + Yrs metadata, cancellation-aware `outbound.reserve()` for immediate `LIVEDOC-007` revocation cutoff, `PresenceLeft`, atomic `close()` fence, and `Drop` cleanup).
- **#3213** (closes #3212): TypeScript Yjs `RelativePosition` comment anchor codec (`relative-anchors.ts`), wire-compatible binary `SyncFrame` codec (`binary-sync-codec.ts`), and `scripts/generate-live-docs-limits.mjs` deriving frontend protocol limits directly from their Rust owners.

### Release Load Simulation Results (Single-Node VM, PostgreSQL 16 + Floci 2.6.0 S3)
Command: `NESSA_FLOCI_ENDPOINT=http://127.0.0.1:4566 NESSA_POSTGRES_URL=postgres://nessa:nessa@127.0.0.1:5432/nessa NESSA_LOAD_SIM=1 cargo test --release -p nessa-artifacts-s3 --test floci_and_load -- --nocapture`

| Workload | Before WAL Group Commit (`#3186`) | After WAL Group Commit (`#3205`) |
| --- | --- | --- |
| Artifact writes (PG16 + Floci S3, 50 orgs, 32 workers, 1,000 ops) | 155.3 ops/s (`p50=204.4ms`, `p95=281.0ms`, `p99=308.6ms`) | 164.1 ops/s (`p50=194.2ms`, `p95=269.3ms`, `p99=309.0ms`) |
| Org-scoped library `walk` + `facets` (PG16, 1,000 rows / 50 orgs, 500 ops) | 263.6 ops/s (`p50=118.3ms`, `p95=147.7ms`, `p99=158.7ms`) | 259.0 ops/s (`p50=120.5ms`, `p95=154.4ms`, `p99=176.3ms`) |
| Batched comment reads (PG16, 30 threads x 10 replies, 500 ops) | 417.2 ops/s (`p50=76.0ms`, `p95=96.4ms`, `p99=102.4ms`) | 413.7 ops/s (`p50=74.1ms`, `p95=100.3ms`, `p99=111.6ms`) |
| `LiveDocs::save()` + PG16 WAL + Floci S3 (50 docs x 5 editors = 250 concurrent, 750 ops) | 69.1 ops/s (`p50=403.5ms`, `p95=591.8ms`, `p99=1,039.1ms`) | **80.9 ops/s (+17%)** (`p50=332.8ms (-17.5%)`, `p95=750.5ms`, `p99=1,095.4ms`) |

### Remaining (Cloud deployment cutover)
- Mount HTTP/WS upgrade route in `nessa-server` delegating to `DocHub::connect_binary()` and switch desktop `live-docs` client transport from chunked JSON RPC to `binary-sync-codec.ts` (then retire `DocsGetPart` chunking, `SIGNAL_LANE = 16`, and legacy `<ArtifactMerge>` fallback).
- Wire `DocLeases` + `doc_worker_for` + `CellRouter` into the multi-pod Nessa Cloud `DocWorker` / Edge deployment topology and retire cloud-to-cloud `SharedDocs` mirroring in favor of direct Cedar-gated room sharing.
- Add periodic S3 snapshot checkpoint compaction for long-lived documents (lifting the hard `MAX_VERSIONS = 200` ceiling with rolling retention).

