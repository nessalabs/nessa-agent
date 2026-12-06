import { test } from "node:test"
import assert from "node:assert/strict"
import { summarize } from "./chat-paint.mjs"

test("a five-second miss stays above every observed latency in the rank", () => {
  const samples = [{ peerPaintMs: 100 }, { peerPaintMs: 200 }, { peerPaintMs: null }]
  assert.deepEqual(summarize(samples, 150), {
    samples: 3,
    missesAt5s: 1,
    withinTarget: 1,
    targetMs: 150,
    p50: 200,
    p95: null,
    p99: null,
  })
  assert.equal(summarize([], 150).p50, null)
})
