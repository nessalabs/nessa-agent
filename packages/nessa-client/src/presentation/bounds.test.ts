import { expect, it } from "vitest"
import cloudSchema from "../../../../protocol/product/areas/cloud/schema.json"
import deskSchema from "../../../../protocol/product/areas/desk/schema.json"
import { toBase64 } from "../application/base64.js"
import {
  conversationTitle,
  docPieceBytes,
  personInviteFault,
  terminalInputLimit,
} from "./bounds.js"

const shapes = {
  ...cloudSchema.$defs,
  ...deskSchema.$defs,
} as unknown as Record<string, { properties: Record<string, { maxLength?: number }> }>

it.each([
  ["DocsChangeParams", "data"],
  ["DocsJoinParams", "have"],
  ["DocsGetPartResult", "data"],
  ["DocChanged", "data"],
])("a document's piece is as large as %s.%s takes", (name, field) => {
  const piece = toBase64(new Uint8Array(docPieceBytes))
  expect(piece.length).toBe(shapes[name].properties[field].maxLength)
})

it("fills one terminal input with the most it takes", () => {
  const input = toBase64(new Uint8Array(terminalInputLimit))
  expect(input.length).toBe(shapes.TerminalsWriteParams.properties.data.maxLength)
})

it.each([
  ["  Rain \n  plan\t ", "Rain plan"],
  ["   \n\t ", null],
  ["Plan\u0007trip\u0085now", "Plan trip now"],
  ["\u0000\u001f", null],
  ["🌧".repeat(48) + " more", "🌧".repeat(48)],
  ["a".repeat(47) + " b", "a".repeat(47)],
])("makes %j the title %j", (text, title) => {
  expect(conversationTitle(text)).toBe(title)
})

it.each([
  [{ email: "a@b" }, undefined],
  [{ email: "a@b", displayName: "🌧".repeat(64) }, undefined],
  [{ email: "a@b", displayName: "🌧".repeat(65) }, "displayName"],
  [{ email: "" }, "email"],
  [{ email: "a".repeat(251) + "@b.d" }, "email"],
  [{ email: "é".repeat(127) + "@b" }, "email"],
])("finds what is wrong with an invitation", (invite, fault) => {
  expect(personInviteFault(invite)).toBe(fault)
})
