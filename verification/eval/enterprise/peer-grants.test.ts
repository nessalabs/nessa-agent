import assert from "node:assert/strict"
import { test } from "node:test"
import { findDirectoryGrant, type DirectoryGrantsWire } from "./peer-grants.ts"

test("a folder lookup reaches later grant pages and stops at the final one", async () => {
  const calls: { readonly after?: string }[] = []
  const wire: DirectoryGrantsWire = {
    async request(method, params) {
      assert.equal(method, "directory.grants")
      calls.push(params)
      return params.after
        ? { grants: [{ receiverId: "b", capabilities: ["read"] }] }
        : { grants: [{ receiverId: "a", capabilities: ["read"] }], next: "r:a" }
    },
  }
  const found = await findDirectoryGrant(wire, (row) => row.receiverId === "b")
  assert.equal(found?.receiverId, "b")
  assert.deepEqual(calls, [{}, { after: "r:a" }])
  assert.equal(await findDirectoryGrant(wire, () => false), undefined)
})

test("a repeated grant cursor refuses the lookup", async () => {
  const wire: DirectoryGrantsWire = {
    request: async () => ({
      grants: [{ receiverId: "a", capabilities: ["read"] }],
      next: "r:a",
    }),
  }
  await assert.rejects(
    findDirectoryGrant(wire, () => false),
    /invalid continuation/,
  )
})
