import assert from "node:assert/strict"
import test from "node:test"

import { screens } from "./coherence-screens.mjs"

test("coherence-screens auto-discovers all sharded screens with unique names", () => {
  assert.ok(screens.length >= 440, `expected >= 440 screens, got ${screens.length}`)
  const seen = new Set()
  const duplicates = []
  for (const screen of screens) {
    assert.equal(typeof screen.name, "string", "every screen must have a string name")
    assert.ok(screen.name.length > 0, "screen name must be non-empty")
    if (seen.has(screen.name)) duplicates.push(screen.name)
    seen.add(screen.name)
  }
  assert.deepEqual(duplicates, [], `duplicate screen names: ${duplicates.join(", ")}`)
})
