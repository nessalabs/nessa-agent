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

### Completed (Phase 0 & Phase 1 storage/hot-path foundation)
- **#3137**: ADR 3132, Postgres semaphore scaling (4 -> 16), hot-path SQL indexes, bounded `LiveDocs::versioned` retries, idle `KeyKeeper::turns` pruning, linear `O(n)` chunk reassembly, `tellLost()`/`leaveTimers` fixes, bounded `createArtifactDrafts`, rAF-throttled `MutationObserver` & scroll tracking.
- **#3151** (closes #3142): Organization-scoped SQL library `walk()` and `facets()` + composite indexes (`artifacts_by_org_seq`, `artifacts_by_org_recent`).
- **#3157** (closes #3154): Batched SQL comment reply counts & windowed `ROW_NUMBER()` newest-reply previews (4 constant queries vs up to 66).
- **#3164** (closes #3160): Organization-scoped SQL `FolderWalk` + composite indexes (`folders_by_org_seq`, `folders_by_org_project_seq`).
- **#3166** (closes #3165): O(1) `ArtifactStore::version()` lookup in `version_text` & eliminated redundant `admit_comment()` calls on replies, resolves, and unanchored threads.
- **#3170** (closes #3168): Materialized `owner_quotas` & `chat_quotas` tables replacing `SUM(held)` scans, updated atomically via `QuotaBatch` in strict global lock order (`artifacts` -> `owner_quotas` -> `chat_quotas`).
- **#3173** (closes #3171): Coalesced `TickState` background tending queue with bounded `TEND_CONCURRENCY = 32` worker pool + skipping future-scheduled idle recovery slots.
- **#3175** (closes #3174): 2-level hex prefix sharding in `ArtifactFiles` with mutex-guarded ancestor fsync tracking and boundary flat-to-sharded migration.

### Remaining (Phase 1 cloud/protocol + Phase 2 multi-tenant cells)
- Object-storage (`S3/R2/GCS`) `ArtifactBytes` adapter with DB-leased GC.
- Unified CRDT WAL (200ms batching) + S3 snapshot checkpoints (removing `MAX_VERSIONS = 200` and `owed`/`settle_held`).
- Yjs `RelativePosition` comment anchors and retiring legacy Markdown draft/3-way merge fallback.
- Native binary WebSocket Yjs sync (retiring `DocsGetPart` chunking and `SIGNAL_LANE = 16`, which must stay bounded at 16 under the legacy chunked protocol to satisfy `LIVEDOC-014` access-revocation cutoff), stateless WS Edge + consistent-hash `DocWorker` pool with distributed epoch leases, direct Cedar-gated room sharing (retiring cloud-to-cloud `SharedDocs` mirroring), and `organization_id -> Cell` edge routing.
