import assert from "node:assert/strict"
import { test } from "node:test"
import { findDirectoryGrant, type FolderGrant, type GrantLister } from "./peer-grants.ts"

const grant = { revision: 1, capabilities: ["read"] } satisfies Partial<FolderGrant>

test("a folder lookup reaches later grant pages and stops at the final one", async () => {
  const calls: { readonly after?: string }[] = []
  const owner: GrantLister = {
    sharing: {
      async listFolderGrants(params = {}) {
        calls.push(params)
        return params.after
          ? { grants: [{ ...grant, receiverId: "b" }] }
          : { grants: [{ ...grant, receiverId: "a" }], next: "r:a" }
      },
    },
  }
  const found = await findDirectoryGrant(owner, (row) => row.receiverId === "b")
  assert.equal(found?.receiverId, "b")
  assert.deepEqual(calls, [{}, { after: "r:a" }])
  assert.equal(await findDirectoryGrant(owner, () => false), undefined)
})

test("a repeated grant cursor refuses the lookup", async () => {
  const owner: GrantLister = {
    sharing: {
      listFolderGrants: async () => ({
        grants: [{ ...grant, receiverId: "a" }],
        next: "r:a",
      }),
    },
  }
  await assert.rejects(
    findDirectoryGrant(owner, () => false),
    /invalid continuation/,
  )
})
