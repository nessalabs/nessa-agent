# Nessa Cloud on Cloudflare (R2 + Workers Edge Router + Hyperdrive)

Everything in Nessa Cloud's multi-cell live-docs architecture (ADR 3132) runs natively on
Cloudflare's stack with zero vendor lock-in:

1. **Cloudflare R2 (S3-compatible object storage)** for `S3ArtifactBytes` and `S3DocCheckpoints`
2. **Cloudflare Workers (`nessa-live-docs-edge`)** for global TLS + WebSocket termination and Jump Consistent Hash (`doc_id` -> `doc-worker-<shard>`) routing
3. **Cloudflare Tunnel (`cloudflared`)** to expose private `DocWorker` pods (`doc-worker-0..N`) to the Worker without public IPs
4. **Cloudflare Hyperdrive** (optional) in front of PostgreSQL 16 for regional connection pooling

## 1. Configure `nessa-server` pods for Cloudflare R2

Create an R2 bucket (for example `nessa-cell-shared-1`) and an R2 API token with Object
Read & Write permissions, then set these environment variables on your `DocWorker` pods:

```bash
NESSA_ARTIFACT_BUCKET=nessa-cell-shared-1
NESSA_ARTIFACT_REGION=auto
NESSA_ARTIFACT_ENDPOINT=https://<CLOUDFLARE_ACCOUNT_ID>.r2.cloudflarestorage.com
NESSA_ARTIFACT_PREFIX=blobs
AWS_ACCESS_KEY_ID=<R2_ACCESS_KEY_ID>
AWS_SECRET_ACCESS_KEY=<R2_SECRET_ACCESS_KEY>
NESSA_CELL_SHARD_COUNT=4
NESSA_WORKER_POD_NAME=doc-worker-0
NESSA_DISABLE_SHARED_DOCS_MIRRORING=yes
```

`S3ArtifactBytes` and `S3DocCheckpoints` use standard AWS SigV4 path-style requests with
`region = auto`, which maps directly to Cloudflare R2's S3 API (and zero egress fees).

## 2. Deploy the Cloudflare Edge Router Worker

Update `wrangler.toml` with your cell origins (`SHARD_ORIGIN_TEMPLATE` and optional
`DEDICATED_CELLS_JSON` for dedicated Enterprise cells), then deploy:

```bash
cd deploy/cloudflare/live-docs-edge
npx wrangler dev     # test locally
npx wrangler deploy  # deploy globally to Cloudflare
```

The Worker uses the exact same 64-bit FNV-1a + Jump Consistent Hash as
`crates/nessa-docs-core/src/shard_ring.rs` (`doc_worker_for` / `CellRouter`), routing
`/ws/live-docs?doc_id=<id>` WebSocket upgrades and `POST /ws/live-docs/ticket` requests
directly to the owning `DocWorker` shard.

When `DEDICATED_CELLS_JSON` is configured, set the `CELL_ROUTING_SECRET` Worker secret
(`wrangler secret put CELL_ROUTING_SECRET`). Dedicated Enterprise cell routing requires an
HMAC-SHA256 signed `x-nessa-cell-token` header or `cell_token` query parameter; unsigned or
spoofed `x-nessa-org-id` / `org_id` values are rejected with `401`.
