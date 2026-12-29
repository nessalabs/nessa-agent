# Nessa Cloud Multi-Cell Live-Docs Deployment (ADR 3132)

This directory contains the Kubernetes Kustomize manifests for running multi-tenant
`DocWorker` StatefulSet cells (`doc-worker-0..N`) backed by PostgreSQL 16 (`doc_leases` +
sharded WAL group commit) and S3 (`S3ArtifactBytes` + `S3DocCheckpoints`), along with a
100% local Docker Compose stack for running the same PostgreSQL 16 + Floci S3 cell
topology locally.

Each `DocWorker` pod reads `NESSA_CELL_SHARD_COUNT` and `NESSA_WORKER_POD_NAME` (parsing
its StatefulSet ordinal) to initialize its `CellWorker` lease coordinator, and exposes
`/health` for Kubernetes probes plus `/ws/live-docs` and `POST /ws/live-docs/ticket`.
Edge Ingress/Envoy routes live-doc WebSocket connections by consistent hash of `doc_id`
directly to `doc-worker-<shard>.doc-worker.<namespace>.svc.cluster.local:8080`.

## Local Multi-Cell Testing

Start PostgreSQL 16 and Floci S3 locally:

```bash
docker compose -f deploy/k8s/multi-cell/docker-compose.local.yml up -d
```

Run the `--release` multi-cell, 500-editor binary Yjs sync, and S3 checkpoint compaction
simulator locally:

```bash
NESSA_FLOCI_ENDPOINT=http://127.0.0.1:4566 \
NESSA_POSTGRES_URL=postgres://nessa:nessa@127.0.0.1:5432/nessa \
NESSA_LOAD_SIM=1 \
cargo test --release -p nessa-artifacts-s3 --test multi_cell_sim -- --nocapture --test-threads=1
```

Or run 100% locally without Docker (in-memory leases/WAL + fsync local-disk checkpoints):

```bash
NESSA_LOAD_SIM=1 \
cargo test --release -p nessa-artifacts-s3 --test multi_cell_sim local_multi_cell_traffic_simulation -- --nocapture
```

## Kubernetes Deployment

- **Shared multi-tenant cell (4 `DocWorker` shards):**
  ```bash
  kubectl apply -k deploy/k8s/multi-cell/overlays/shared-cell
  ```
- **Dedicated Enterprise cell (8 `DocWorker` shards):**
  ```bash
  kubectl apply -k deploy/k8s/multi-cell/overlays/enterprise-cell
  ```

Both overlays set `NESSA_DISABLE_SHARED_DOCS_MIRRORING=yes` so cloud-to-cloud `SharedDocs`
mirroring is disabled in favor of direct Cedar-gated room sharing.
