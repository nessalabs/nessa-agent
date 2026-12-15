import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import Ajv2020 from "ajv/dist/2020.js"

function load(path) {
  return JSON.parse(readFileSync(new URL("../protocol/" + path, import.meta.url), "utf8"))
}

const ajv = new Ajv2020({ strict: false })
ajv.addSchema(load("product/v1.json"))
const validateFrame = ajv.compile(load("providers/v1.json"))
const validateContent = ajv.getSchema("nessa://protocol/providers/v1#/$defs/content")
const { frames, content } = load("providers/vectors.json")
const review = content.find(
  (entry) => entry.name === "snapshot-and-checkout-review",
).value

function frame(name) {
  return structuredClone(frames.find((entry) => entry.name === name).frame)
}

function roundTrip(version, status) {
  const page = frame("multiple-descriptors")
  const descriptor = page.body.changes.find((change) => change.contentKind === "review")
  descriptor.version = version
  assert.ok(validateFrame(page))
  const request = frame("fetch-version")
  request.body.version = descriptor.version
  assert.equal(request.body.handle, descriptor.handle)
  assert.ok(validateFrame(request))
  const reply = frame("last-chunk")
  reply.body.data = Buffer.from(JSON.stringify({ ...review, status })).toString("hex")
  const received = JSON.parse(JSON.stringify(reply))
  assert.ok(validateFrame(received))
  assert.equal(received.id, request.id)
  assert.equal(received.classification, "localOnly")
  const decoded = JSON.parse(Buffer.from(received.body.data, "hex").toString("utf8"))
  assert.ok(validateContent(decoded))
  assert.deepEqual(decoded.status, status)
  return decoded
}

test("[PROVIDER-006|test|same-revision-status] independent updates retain approval", () => {
  const before = roundTrip("before", review.status)
  for (const [version, update] of Object.entries({
    failed: { checks: [{ name: "Tests", status: "fail", detail: "Assertion failed" }] },
    pending: { checks: "pending" },
    conflicting: { mergeability: "conflicting" },
    blocked: { mergeability: "blocked" },
    draft: { lifecycle: "draft" },
    closed: { lifecycle: "closed" },
    merged: { lifecycle: "merged" },
  })) {
    const after = roundTrip(version, { ...before.status, ...update })
    assert.notDeepEqual(after.status, before.status)
    assert.deepEqual(after.revisions, before.revisions)
    assert.deepEqual(after.verdicts, before.verdicts)
  }
})

test("[PROVIDER-006|test|unavailable-status] unknown facts survive a read", () => {
  const unavailable = {
    lifecycle: "unavailable",
    checks: "unavailable",
    mergeability: "unavailable",
  }
  roundTrip("snapshot", unavailable)
  for (const field of Object.keys(unavailable)) {
    roundTrip(field, { ...review.status, [field]: "unavailable" })
    const incomplete = { ...review.status }
    delete incomplete[field]
    assert.equal(validateContent({ ...review, status: incomplete }), false)
  }
  for (const checks of [[], "success", [{ name: "Build" }]]) {
    assert.equal(
      validateContent({ ...review, status: { ...review.status, checks } }),
      false,
    )
  }
})
