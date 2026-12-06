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

test("the router schema refuses a cell of more than 1024 replicas", () => {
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
  assert.equal(update(cell(1024)), true)
  assert.equal(update(cell(1025)), false)
})
