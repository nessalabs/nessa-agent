import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { cellForOrg, docWorkerFor } from "./shard-ring.ts"
import { resolveShardOrigin, signCellToken, verifyCellToken } from "./index.ts"

const RUST_OWNER_PATH = new URL(
  "../../../../crates/nessa-docs-core/src/shard_ring.rs",
  import.meta.url,
)

const TEST_SECRET = "test-cell-routing-secret-32-bytes"
const NOW_MS = 1_750_000_000_000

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

test("ticket issuance and WebSocket upgrade preserve exact worker affinity with signed cell token", async () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1,shared-2",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
    CELL_SHARDS_JSON: JSON.stringify({ "shared-1": 4, "shared-2": 4, "ent-acme": 8 }),
    CELL_ROUTING_SECRET: TEST_SECRET,
  }
  const token = await signCellToken(
    { orgId: "org-ent-acme", exp: NOW_MS + 60_000 },
    TEST_SECRET,
  )
  const ticketRes = await resolveShardOrigin(
    new URL(
      `https://edge.nessa.cloud/ws/live-docs/ticket?doc_id=doc-1&cell_token=${token}`,
    ),
    new Headers(),
    env,
    NOW_MS,
  )
  const wsRes = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers({ "x-nessa-cell-token": token }),
    env,
    NOW_MS,
  )
  assert.ok(!(ticketRes instanceof Response))
  assert.ok(!(wsRes instanceof Response))
  assert.equal(ticketRes.cell, "ent-acme")
  assert.equal(ticketRes.shard, 6)
  assert.equal(ticketRes.orgId, "org-ent-acme")
  assert.equal(ticketRes.targetUrl.searchParams.has("cell_token"), false)
  assert.equal(wsRes.cell, ticketRes.cell)
  assert.equal(wsRes.shard, ticketRes.shard)
  assert.equal(wsRes.targetUrl.origin, ticketRes.targetUrl.origin)
})

test("rejects spoofed x-nessa-org-id and org_id without valid signed cell token", async () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1,shared-2",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
    CELL_SHARDS_JSON: JSON.stringify({ "shared-1": 4, "shared-2": 4, "ent-acme": 8 }),
    CELL_ROUTING_SECRET: TEST_SECRET,
  }

  const spoofedHeader = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers({ "x-nessa-org-id": "org-ent-acme" }),
    env,
    NOW_MS,
  )
  assert.ok(spoofedHeader instanceof Response)
  assert.equal(spoofedHeader.status, 401)

  const spoofedQuery = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1&org_id=org-ent-acme"),
    new Headers(),
    env,
    NOW_MS,
  )
  assert.ok(spoofedQuery instanceof Response)
  assert.equal(spoofedQuery.status, 401)

  const defaultHeaderWithSpoofedQuery = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1&org_id=org-ent-acme"),
    new Headers({ "x-nessa-org-id": "default" }),
    env,
    NOW_MS,
  )
  assert.ok(defaultHeaderWithSpoofedQuery instanceof Response)
  assert.equal(defaultHeaderWithSpoofedQuery.status, 401)

  const otherToken = await signCellToken(
    { orgId: "org-regular", exp: NOW_MS + 60_000 },
    TEST_SECRET,
  )
  const mixedSpoof = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1&org_id=org-ent-acme"),
    new Headers({
      "x-nessa-cell-token": otherToken,
      "x-nessa-org-id": "org-ent-acme",
    }),
    env,
    NOW_MS,
  )
  assert.ok(!(mixedSpoof instanceof Response))
  assert.equal(mixedSpoof.orgId, "org-regular")
  assert.notEqual(mixedSpoof.cell, "ent-acme")
  assert.equal(mixedSpoof.targetUrl.searchParams.has("org_id"), false)
})

test("rejects expired, tampered, wrong-secret, and misconfigured dedicated-cell requests", async () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
    CELL_ROUTING_SECRET: TEST_SECRET,
  }

  const expired = await signCellToken(
    { orgId: "org-ent-acme", exp: NOW_MS - 1 },
    TEST_SECRET,
  )
  assert.equal(await verifyCellToken(expired, TEST_SECRET, NOW_MS), undefined)
  const expiredRes = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers({ "x-nessa-cell-token": expired }),
    env,
    NOW_MS,
  )
  assert.ok(expiredRes instanceof Response)
  assert.equal(expiredRes.status, 401)

  const valid = await signCellToken(
    { orgId: "org-ent-acme", exp: NOW_MS + 60_000 },
    TEST_SECRET,
  )
  const [payloadB64, sigB64] = valid.split(".")
  const tamperedSig = `${sigB64.slice(0, -1)}${sigB64.endsWith("A") ? "B" : "A"}`
  const tamperedRes = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers({ "x-nessa-cell-token": `${payloadB64}.${tamperedSig}` }),
    env,
    NOW_MS,
  )
  assert.ok(tamperedRes instanceof Response)
  assert.equal(tamperedRes.status, 401)

  const wrongSecret = await signCellToken(
    { orgId: "org-ent-acme", exp: NOW_MS + 60_000 },
    "different-secret",
  )
  const wrongSecretRes = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers({ "x-nessa-cell-token": wrongSecret }),
    env,
    NOW_MS,
  )
  assert.ok(wrongSecretRes instanceof Response)
  assert.equal(wrongSecretRes.status, 401)

  const missingSecretEnv = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
    DEDICATED_CELLS_JSON: JSON.stringify({ "org-ent-acme": "ent-acme" }),
  }
  const misconfigured = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers(),
    missingSecretEnv,
    NOW_MS,
  )
  assert.ok(misconfigured instanceof Response)
  assert.equal(misconfigured.status, 500)
})

test("supports default single-cell routing and rejects missing doc_id or evil paths", async () => {
  const env = {
    CELL_SHARD_COUNT: "4",
    SHARED_CELLS: "shared-1",
    SHARD_ORIGIN_TEMPLATE: "https://doc-worker-{shard}.{cell}.internal.nessa.cloud",
  }
  const defaultRes = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs?doc_id=doc-1"),
    new Headers(),
    env,
    NOW_MS,
  )
  assert.ok(!(defaultRes instanceof Response))
  assert.equal(defaultRes.cell, "shared-1")
  assert.equal(defaultRes.orgId, "default")
  assert.equal(defaultRes.shard, 3)

  const missingDoc = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud/ws/live-docs/ticket"),
    new Headers(),
    env,
    NOW_MS,
  )
  assert.ok(missingDoc instanceof Response)
  assert.equal(missingDoc.status, 400)

  const evilPath = await resolveShardOrigin(
    new URL("https://edge.nessa.cloud//example.com/ws/live-docs?doc_id=doc-1"),
    new Headers(),
    env,
    NOW_MS,
  )
  assert.ok(evilPath instanceof Response)
  assert.equal(evilPath.status, 404)

  const dedicated = { "org-ent-acme": "ent-acme" }
  assert.equal(
    cellForOrg("org-ent-acme", ["shared-1", "shared-2"], dedicated),
    "ent-acme",
  )
})
