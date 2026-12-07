import assert from "node:assert/strict"
import { test } from "node:test"
import {
  readCarrierTrace,
  sampleWitness,
  reconnectWitnesses,
  verifiedCarrier,
} from "./chat-carrier-witness.mjs"

test("a later page on the same relay cannot claim a marker applied by another carrier", () => {
  const start = Math.floor(Date.now())
  const row = (ms, message, fields) =>
    JSON.stringify({
      timestamp: new Date(start + ms).toISOString(),
      fields: { message, conversation: "wanted", ...fields },
    })
  const follower = {
    log: () =>
      [
        row(-40, "retained LivePage accepted", { route: "relay" }),
        row(1, "retained LivePage arming", { after: 30 }),
        row(2, "retained LivePage arming", { after: 0 }),
        row(2, "retained LivePage committed", { after: 30, position: 45 }),
        row(3, "retained LivePage arming", { after: 45 }),
        row(4, "retained LivePage committed", { after: 45, position: 60 }),
      ].join("\n"),
  }
  const origin = {
    log: () => row(1, "Product record request", { method: "conversation.recordsPage" }),
  }
  const sample = {
    actionNodeMs: start - performance.timeOrigin,
    applied: { position: "000000000000001e", observedMs: 8 },
  }
  const trace = readCarrierTrace(origin, follower, "wanted", "relay")
  assert.equal(sampleWitness(sample, trace).coveringPosition, null)
  sample.applied.position = "000000000000002d"
  const received = sampleWitness(sample, trace)
  assert.equal(received.coveringPosition, "45")
  assert.deepEqual(received.productRecordRequestsBeforeApply, [
    "conversation.recordsPage",
  ])
  assert.equal(
    sampleWitness(sample, readCarrierTrace(origin, follower, "wanted", "direct"))
      .acceptedMs,
    null,
  )
  assert.equal(readCarrierTrace(origin, follower, "want", "relay").arms.length, 0)
})

test("recovery qualifies each offline marker against a newly accepted carrier", () => {
  const start = Math.floor(Date.now())
  const reconnect = {
    restoredNodeMs: start - performance.timeOrigin,
    applied: [
      { marker: "A", position: "000a", ms: 10 },
      { marker: "B", position: "000b", ms: 10 },
      { marker: "C", position: "000c", ms: 20 },
    ],
  }
  const trace = {
    accept: [{ time: start - 10 }, { time: start + 1 }],
    arms: [],
    commits: [{ time: start + 9, after: 9, position: 11 }],
    product: [{ time: start + 15, method: "conversation.recordsPage" }],
  }
  const witnesses = reconnectWitnesses(reconnect, trace)
  assert.deepEqual(
    witnesses.map((w) => verifiedCarrier(w, "live")),
    [true, true, false],
  )
  assert.deepEqual(
    witnesses.map((w) => verifiedCarrier(w, "product")),
    [false, false, true],
  )
  trace.accept.pop()
  assert.equal(verifiedCarrier(reconnectWitnesses(reconnect, trace)[0], "live"), false)
})
