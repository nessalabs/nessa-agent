import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import test from "node:test"

import Ajv2020 from "ajv/dist/2020.js"

const read = (name) =>
  JSON.parse(
    readFileSync(new URL(`../protocol/enterprise/${name}`, import.meta.url), "utf8"),
  )

const schema = read("v1.json")
const vectors = read("vectors.json")
const ajv = new Ajv2020({ allErrors: true, strict: true })
ajv.addSchema(schema)
const validator = (name) => ajv.getSchema(`${schema.$id}#/$defs/${name}`)

test("the shared enterprise vectors match the enterprise schema", () => {
  const validate = validator("Vectors")
  assert.equal(validate(vectors), true, JSON.stringify(validate.errors, null, 2))
})

test("the enterprise schema accepts exactly what the wire cases say", () => {
  for (const { name, def, value, schema: accepted, decoder } of vectors.wire) {
    assert.equal(validator(def)(value), accepted, name)
    assert.ok(
      accepted || !decoder,
      `${name}: the decoder accepts nothing the schema refuses`,
    )
    if (accepted && !decoder) assert.match(name, /the schema cannot say\)$/, name)
  }
})

test("every request method and every error code has a case", () => {
  const methods = schema.$defs.Request.oneOf.map((entry) => entry.properties.method.const)
  const codes = schema.$defs.ErrorCode.enum
  const accepted = vectors.wire.filter((entry) => entry.schema && entry.decoder)
  for (const method of methods)
    assert.ok(
      accepted.some((entry) => entry.value.method === method),
      method,
    )
  for (const code of codes)
    assert.ok(
      accepted.some((entry) => entry.value.error?.code === code),
      code,
    )
})

test("the enterprise schema takes each publication bound and refuses one past it", () => {
  const publish = vectors.wire.find((entry) => entry.name === "publish").value
  const alphabet = "abcdefghijklmnopqrstuvwxyz234567"
  const person = (index) =>
    `pe_${Array.from({ length: 26 }, (_, place) => alphabet[Math.floor(index / 32 ** (25 - place)) % 32]).join("")}`
  const item = {
    members: person,
    needs: (index) => ({ kind: "person", person: person(index) }),
    teams: (index) => ({ group: `g${index}`, name: "Team" }),
  }
  const validate = validator("Request")
  for (const [field, bound] of [
    ["members", 10000],
    ["needs", 10000],
    ["teams", 1000],
  ]) {
    const sized = (count) => ({
      ...publish,
      params: {
        publication: {
          ...publish.params.publication,
          [field]: Array.from({ length: count }, (_, index) => item[field](index)),
        },
      },
    })
    assert.equal(validate(sized(bound)), true, `${field} at the bound`)
    assert.equal(validate(sized(bound + 1)), false, `${field} past the bound`)
  }
})

test("the enterprise schema and vectors are what their generator writes", () => {
  const generator = fileURLToPath(
    new URL("./enterprise-protocol/generate.py", import.meta.url),
  )
  execFileSync("python3", [generator, "--check"], { stdio: "pipe" })
})
