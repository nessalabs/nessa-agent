import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { frame, validateFrame } from "./providers/wire.mjs"

const fixture = fileURLToPath(new URL("./providers/polling-fake.mjs", import.meta.url))

function poll(cursor, mode = "normal") {
  const open = frame("open-scope")
  const request = { ...frame("start-scan"), id: "poll-2", body: { cursor } }
  assert.ok(validateFrame(open))
  assert.ok(validateFrame(request))
  const child = spawnSync(process.execPath, [fixture, mode], {
    env: {},
    encoding: "utf8",
    timeout: 5000,
    input: JSON.stringify(open) + "\n" + JSON.stringify(request) + "\n",
  })
  assert.ifError(child.error)
  assert.equal(child.status, 0)
  assert.equal(child.stderr, "")
  const [first, second, ...tail] = child.stdout.split("\n")
  assert.ok(validateFrame(JSON.parse(first)))
  assert.deepEqual(JSON.parse(first), frame("read-only-poll"))
  if (mode === "truncate") {
    assert.deepEqual(tail, [])
    assert.throws(() => JSON.parse(second), SyntaxError)
    return second
  }
  assert.deepEqual(tail, [""])
  const reply = JSON.parse(second)
  assert.ok(validateFrame(reply))
  assert.equal(reply.id, request.id)
  if (reply.direction === "reply") {
    assert.equal(reply.op, "changed")
    assert.equal(reply.classification, "localOnly")
  }
  return reply
}

test("[PROVIDER-008|test|restart-replay] rename preserves lineage and reuse does not", () => {
  const first = poll(null).body
  assert.equal(first.more, true)
  assert.equal(first.cursor, frame("opaque-resume").body.cursor)
  const [original] = first.changes
  const second = poll(first.cursor).body
  assert.equal(second.more, false)
  assert.notEqual(second.cursor, first.cursor)
  const [renamed, replacement] = second.changes
  assert.equal(renamed.handle, original.handle)
  assert.notEqual(renamed.version, original.version)
  assert.equal(renamed.address.scope, original.address.scope)
  assert.notEqual(renamed.address.item, original.address.item)
  assert.deepEqual(replacement.address, original.address)
  assert.notEqual(replacement.handle, original.handle)
  assert.deepEqual(poll(second.cursor).body, {
    cursor: second.cursor,
    more: false,
    changes: [],
  })
})

test("[PROVIDER-008|test|interrupted-replay] resume from the last complete cursor", () => {
  const cursor = poll(null).body.cursor
  const complete = poll(cursor)
  const prefix = poll(cursor, "truncate")
  assert.equal(prefix, JSON.stringify(complete).slice(0, -1))
  assert.deepEqual(poll(cursor), complete)
})

test("[PROVIDER-008|test|poll-failures] rate limiting, revocation and expiry are distinct", () => {
  const cursor = poll(null).body.cursor
  for (const code of ["rateLimited", "revoked", "cursorExpired"]) {
    const reply = code === "cursorExpired" ? poll("unknown") : poll(cursor, code)
    assert.equal(reply.direction, "failure")
    assert.equal(reply.code, code)
    assert.ok(!("body" in reply))
  }
})
