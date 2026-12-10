import assert from "node:assert/strict"
import { test } from "node:test"
import { markFindings, type MeasuredRow } from "../desktop/coherence-measure.ts"

function row(mark: MeasuredRow["mark"], markIsTile = true): MeasuredRow {
  return {
    key: 0,
    box: { left: 0, top: 0, right: 300, bottom: 60 },
    text: "Two line row",
    label: { left: 60, top: 12, right: 280, bottom: 28, lines: 2, blockBottom: 46 },
    mark,
    markIsTile,
    actions: [],
  }
}

test("an icon on the first line of a two-line row passes", () => {
  assert.deepEqual(
    markFindings([row({ left: 20, top: 12, right: 36, bottom: 28 }, false)]),
    [],
  )
})

test("a small icon centred on both lines is off its first line", () => {
  const found = markFindings([row({ left: 20, top: 21, right: 36, bottom: 37 }, false)])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /off its first line/)
})

test("a tile that frames every line passes when centred on the text block", () => {
  assert.deepEqual(markFindings([row({ left: 10, top: 9, right: 46, bottom: 49 })]), [])
})

test("a tile that frames every line but sits off their middle is found", () => {
  const found = markFindings([row({ left: 10, top: 0, right: 46, bottom: 46 })])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /centre the tile/)
})

test("a bare icon as tall as the text block is still held to the first line", () => {
  const found = markFindings([row({ left: 10, top: 9, right: 46, bottom: 49 }, false)])
  assert.equal(found.length, 1)
  assert.match(found[0] ?? "", /off its first line/)
})
