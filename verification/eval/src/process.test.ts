import assert from "node:assert/strict"
import { test } from "node:test"
import { workingFolders } from "./process.ts"

test("lsof's field output gives each process its working folder", () => {
  const listing = ["p101", "fcwd", "n/tmp/world/agent", "p202", "fcwd", "n/", ""].join(
    "\n",
  )
  assert.deepEqual(
    [...workingFolders(listing)],
    [
      [101, "/tmp/world/agent"],
      [202, "/"],
    ],
  )
  assert.equal(workingFolders("").size, 0)
})
