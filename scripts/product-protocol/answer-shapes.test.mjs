import assert from "node:assert/strict"
import { readFileSync, readdirSync } from "node:fs"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { answerShapes, shapesReadEarly, namedByClient } from "./answer-shapes.mjs"

const definitions = {
  AskParams: { type: "object", properties: { page: { $ref: "#/$defs/Page" } } },
  Page: { type: "string", maxLength: 8 },
  AskResult: { type: "object", properties: { row: { $ref: "#/$defs/Row" } } },
  Row: { type: "array", items: { $ref: "#/$defs/Row" } },
  Told: { type: "null" },
  Refused: { type: "string" },
}
const methods = { ask: { params: "AskParams", result: "AskResult" } }
const shapesOf = (named, more = {}) =>
  answerShapes({ ...definitions, ...more }, methods, { told: "Told" }, named).shapes

test("the client's table holds what answers and events lead to, and what the client names", () => {
  assert.deepEqual(Object.keys(shapesOf([])), ["AskResult", "Row", "Told"])
  assert.deepEqual(Object.keys(shapesOf(["AskParams"])), [
    "AskParams",
    "AskResult",
    "Page",
    "Row",
    "Told",
  ])
})

test("a name the client does not need, or the schema does not have, is refused", () => {
  assert.throws(() => shapesOf(["Row"]), /Row: an answer or event already leads to it/)
  assert.throws(() => shapesOf(["Missing"]), /Missing: unknown schema/)
})

test("a definition the client never reads is still checked", () => {
  assert.throws(
    () => shapesOf([], { Unread: { type: "string", format: "uri" } }),
    /Unread: unsupported keyword format/,
  )
  assert.throws(
    () => shapesOf([], { Unread: { $ref: "#/$defs/Missing" } }),
    /Unread: unknown schema Missing/,
  )
})

test("a shape read before connecting stands by itself, with no name in it", () => {
  const earlyOf = (early) =>
    answerShapes(definitions, methods, { told: "Told" }, [], early).early
  assert.deepEqual(earlyOf(["AskParams.page"]), {
    "AskParams.page": { type: ["string"], maxLength: 8 },
  })
  assert.deepEqual(earlyOf(["AskParams"]), {
    AskParams: {
      type: ["object"],
      properties: { page: { type: ["string"], maxLength: 8 } },
    },
  })
  const twice = { ...definitions, Both: { $ref: "#/$defs/Page", maxLength: 4 } }
  assert.throws(
    () => answerShapes(twice, methods, { told: "Told" }, [], ["Both"]),
    /Page: maxLength is said here and where it is named/,
  )
  assert.throws(() => earlyOf(["AskParams.size"]), /AskParams.size: the schema does not/)
  assert.throws(() => earlyOf(["Missing.page"]), /Missing.page: the schema does not/)
})

test("every definition named for the client is one its source reads", () => {
  const client = fileURLToPath(
    new URL("../../packages/nessa-client/src/", import.meta.url),
  )
  const source = readdirSync(client, { recursive: true })
    .filter(
      (file) =>
        file.endsWith(".ts") && !file.endsWith(".test.ts") && !file.includes("generated"),
    )
    .map((file) => readFileSync(`${client}${file}`, "utf8"))
    .join("\n")
  assert.deepEqual(
    namedByClient.filter((name) => !source.includes(`"${name}"`)),
    [],
  )
  assert.deepEqual(
    shapesReadEarly.filter(
      (name) =>
        !source.includes(`["${name}"]`) && !source.includes(`earlyShapes.${name}`),
    ),
    [],
  )
})
