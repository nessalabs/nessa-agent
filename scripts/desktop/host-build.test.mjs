import assert from "node:assert/strict"
import test from "node:test"

import { canBuildTheHost } from "./host-build.mjs"

test("only Linux asks pkg-config, and only a found WebKitGTK builds the host", () => {
  const never = () => {
    throw new Error("asked")
  }
  assert.equal(canBuildTheHost("darwin", never), true)
  assert.equal(canBuildTheHost("win32", never), true)
  assert.equal(
    canBuildTheHost("linux", () => ({ status: 0 })),
    true,
  )
  assert.equal(
    canBuildTheHost("linux", () => ({ status: 1 })),
    false,
  )
  assert.equal(
    canBuildTheHost("linux", () => ({ error: new Error("missing") })),
    false,
  )
})
