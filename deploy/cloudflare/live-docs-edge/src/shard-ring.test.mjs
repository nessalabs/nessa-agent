import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { cellForOrg, docWorkerFor } from "./shard-ring.ts"
import { resolveShardOrigin } from "./index.ts"

const RUST_OWNER_PATH = new URL(
  "../../../../crates/nessa-docs-core/src/shard_ring.rs",
  import.meta.url,
)

test("shard-ring constants and golden vectors match Rust owner", () => {
  const rustSource = readFileSync(RUST_OWNER_PATH, "utf8")
  assert.ok(rustSource.includes("0xcbf2_9ce4_8422_2325"))
  assert.ok(rustSource.includes("0x0000_0100_0000_01b3"))
  assert.ok(rustSource.includes("2_862_933_555_777_941_757"))

  assert.equal(docWorkerFor("doc-alpha", 0), undefined)
  assert.equal(docWorkerFor("doc-alpha", 1), 0)
  const expectedVectors = [
    ["doc-1", 4, 3],
    ["doc-1", 8, 6],
    ["doc-42", 4, 2],
    ["doc-42", 8, 4],
    ["org-ent-acme", 2, 1],
  ]
  for (const [docId, shards, expected] of expectedVectors) {
    assert.equal(docWorkerFor(docId, shards), expected)
  }
})

test("ticket issuance and WebSocket upgrade preserve exact worker affinity", () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1,shared-2",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
    CELL_SHARDS_JSON: JSON.stringify({ "shared-1": 4, "shared-2": 4, "ent-acme": 8 }),
  }
  const ticketRes = resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs/ticket?doc_id=doc-1&org_id=org-ent-acme"),
    new Headers(),
    env,
  )
  const wsRes = resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1&org_id=org-ent-acme"),
    new Headers(),
    env,
  )
  assert.ok(!(ticketRes instanceof Response))
  assert.ok(!(wsRes instanceof Response))
  assert.equal(ticketRes.cell, "ent-acme")
  assert.equal(ticketRes.shard, 6)
  assert.equal(wsRes.cell, ticketRes.cell)
  assert.equal(wsRes.shard, ticketRes.shard)
  assert.equal(wsRes.targetUrl.origin, ticketRes.targetUrl.origin)
})

test("rejects missing doc_id and prevents protocol-relative path origin override", () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
  }
  const missingDoc = resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs/ticket"),
    new Headers(),
    env,
  )
  assert.ok(missingDoc instanceof Response)
  assert.equal(missingDoc.status, 400)

  const evilPath = resolveShardOrigin(
    new URL("https://edge.nessa.cloud//example.com/ws/live-docs?doc_id=doc-1"),
    new Headers(),
    env,
  )
  assert.ok(evilPath instanceof Response)
  assert.equal(evilPath.status, 404)

  const dedicated = { "org-ent-acme": "ent-acme" }
  assert.equal(cellForOrg("org-ent-acme", ["shared-1", "shared-2"], dedicated), "ent-acme")
})
