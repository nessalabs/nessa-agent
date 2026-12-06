import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import Ajv2020 from "ajv/dist/2020.js"

const read = (name) =>
  JSON.parse(readFileSync(new URL(`../protocol/router/${name}`, import.meta.url), "utf8"))

const schema = read("v1.json")
const ajv = new Ajv2020({ allErrors: true, strict: true })
ajv.addSchema(schema)
const validator = (name) => ajv.getSchema(`${schema.$id}#/$defs/${name}`)

test("the shared router vectors match the router schema", () => {
  const validate = validator("Vectors")
  assert.equal(
    validate(read("vectors.json")),
    true,
    JSON.stringify(validate.errors, null, 2),
  )
})

test("the router schema refuses what the placement types refuse", () => {
  const update = validator("PlacementUpdate")
  const placed = { kind: "deployment", deployment: "acme", cell: "eu1", epoch: "7" }
  assert.equal(update(placed), true)
  for (const bad of [
    { ...placed, epoch: 7 },
    { ...placed, epoch: "0" },
    { ...placed, epoch: "07" },
    { ...placed, deployment: "Acme" },
    { ...placed, deployment: "-acme" },
    { ...placed, extra: 1 },
    { kind: "moved", deployment: "acme" },
    { kind: "key", key: { kind: "native", key: "0A" }, deployment: "acme" },
    { kind: "key", key: { kind: "host", host: "Chat.acme.com" }, deployment: "acme" },
  ]) {
    assert.equal(update(bad), false, JSON.stringify(bad))
  }
})
