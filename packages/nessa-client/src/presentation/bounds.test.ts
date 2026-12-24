import { expect, it } from "vitest"
import protocol from "../../../../protocol/product/v1.json"
import { toBase64 } from "../application/base64.js"
import { docPieceBytes } from "./bounds.js"

const shapes = protocol.$defs as unknown as Record<
  string,
  { properties: Record<string, { maxLength?: number }> }
>

it.each([
  ["DocChangeParams", "data"],
  ["DocJoinParams", "have"],
  ["DocPartResult", "data"],
  ["DocChanged", "data"],
])("a document's piece is as large as %s.%s takes", (name, field) => {
  const piece = toBase64(new Uint8Array(docPieceBytes))
  expect(piece.length).toBe(shapes[name].properties[field].maxLength)
})
