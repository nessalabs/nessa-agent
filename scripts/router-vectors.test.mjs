import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import Ajv2020 from "ajv/dist/2020.js"

const read = (name) =>
  JSON.parse(readFileSync(new URL(`../protocol/router/${name}`, import.meta.url), "utf8"))

const schema = read("v1.json")
const vectors = read("vectors.json")
const ajv = new Ajv2020({ allErrors: true, strict: true })
ajv.addSchema(schema)
const validator = (name) => ajv.getSchema(`${schema.$id}#/$defs/${name}`)

test("the shared router vectors match the router schema", () => {
  const validate = validator("Vectors")
  assert.equal(validate(vectors), true, JSON.stringify(validate.errors, null, 2))
})

test("the router schema accepts exactly what the wire cases say", () => {
  for (const { name, def, value, schema: accepted, decoder } of vectors.wire) {
    assert.equal(validator(def)(value), accepted, name)
    assert.ok(
      accepted || !decoder,
      `${name}: the decoder accepts nothing the schema refuses`,
    )
    if (accepted && !decoder) assert.match(name, /the schema cannot say\)$/, name)
  }
})

test("the router schema bounds the replicas of a cell in one place", () => {
  const bound = schema.$defs.Replicas.maxItems
  assert.equal(JSON.stringify(schema).split('"maxItems"').length - 1, 1)
  const cell = (count) => ({
    kind: "cell",
    cell: "eu1",
    epoch: "1",
    replicas: Array.from({ length: count }, (_, index) => ({
      replica: `r${index}`,
      address: "10.0.0.1:7443",
      weight: 1,
    })),
  })
  const update = validator("PlacementUpdate")
  assert.equal(update(cell(bound)), true)
  assert.equal(update(cell(bound + 1)), false)
})
