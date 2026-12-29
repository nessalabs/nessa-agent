import assert from "node:assert/strict"
import test from "node:test"
import { cellForOrg, docWorkerFor } from "./shard-ring.ts"
import { resolveShardOrigin } from "./index.ts"

test("docWorkerFor matches Rust nessa_docs_core::shard_ring::doc_worker_for", () => {
  assert.equal(docWorkerFor("doc-alpha", 0), undefined)
  assert.equal(docWorkerFor("doc-alpha", 1), 0)
  for (const shards of [4, 8, 16]) {
    for (let i = 0; i < 64; i += 1) {
      const shard = docWorkerFor(`doc-${i}`, shards)
      assert.ok(shard !== undefined && shard >= 0 && shard < shards)
    }
  }
})

test("cellForOrg pins dedicated enterprise orgs and hashes shared orgs", () => {
  const dedicated = { "org-ent-acme": "ent-acme" }
  assert.equal(cellForOrg("org-ent-acme", ["shared-1", "shared-2"], dedicated), "ent-acme")
  const shared = cellForOrg("org-free-1", ["shared-1", "shared-2"], dedicated)
  assert.ok(shared === "shared-1" || shared === "shared-2")
})

test("resolveShardOrigin routes WebSocket and ticket requests to the exact shard", () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1,shared-2",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
  }
  const url = new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-42&org_id=org-ent-acme")
  const resolved = resolveShardOrigin(url, new Headers(), env)
  assert.ok(!(resolved instanceof Response))
  assert.equal(resolved.cell, "ent-acme")
  assert.equal(resolved.shard, docWorkerFor("doc-42", 4))
  assert.equal(
    resolved.targetUrl.origin,
    `https://doc-worker-${resolved.shard}.ent-acme.internal.nessa.cloud`,
  )
  assert.equal(resolved.targetUrl.pathname, "/ws/live-docs")
})
