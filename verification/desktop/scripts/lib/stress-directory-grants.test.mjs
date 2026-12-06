import { strict as assert } from "node:assert"
import { test } from "node:test"

import { findDirectoryGrant } from "../stress-steps/peer.mjs"

test("a folder lookup reaches later grant pages and stops at the final one", async () => {
  const calls = []
  const wire = {
    async request(method, params) {
      assert.equal(method, "directory.grants")
      calls.push(params)
      return params.after
        ? { grants: [{ receiverId: "b" }] }
        : { grants: [{ receiverId: "a" }], next: "r:a" }
    },
  }
  const found = await findDirectoryGrant(wire, (row) => row.receiverId === "b")
  assert.equal(found.receiverId, "b")
  assert.deepEqual(calls, [{}, { after: "r:a" }])
  assert.equal(await findDirectoryGrant(wire, () => false), undefined)
})

test("a repeated grant cursor refuses the lookup", async () => {
  const wire = {
    request: async () => ({ grants: [{ receiverId: "a" }], next: "r:a" }),
  }
  await assert.rejects(
    findDirectoryGrant(wire, () => false),
    /invalid continuation/,
  )
})
