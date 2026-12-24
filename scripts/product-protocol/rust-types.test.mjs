import assert from "node:assert/strict"
import test from "node:test"
import { validateRefusedNulls } from "./rust-types.mjs"

test("a null is refused only where the generated type can refuse it", () => {
  const field = { type: "string", "x-refuses-null": true }
  validateRefusedNulls({ Input: { required: [], properties: { field } } })
  for (const definition of [
    { required: ["field"], properties: { field } },
    { required: [], properties: { list: { type: "array", items: field } } },
    { type: "string", "x-refuses-null": true },
  ])
    assert.throws(
      () => validateRefusedNulls({ Input: definition }),
      /Input: x-refuses-null is only for an optional field/,
    )
})

test("a null is kept only where the field may be left out and may be null", () => {
  const field = { type: ["string", "null"], "x-keeps-null": true }
  validateRefusedNulls({ Input: { required: [], properties: { field } } })
  for (const definition of [
    { required: ["field"], properties: { field } },
    { required: [], properties: { field: { type: "string", "x-keeps-null": true } } },
  ])
    assert.throws(
      () => validateRefusedNulls({ Input: definition }),
      /Input: x-keeps-null is only for an optional field/,
    )
})
