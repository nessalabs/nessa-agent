import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto"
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

const canonical = (value) =>
  Array.isArray(value)
    ? `[${value.map(canonical).join(",")}]`
    : value !== null && typeof value === "object"
      ? `{${Object.keys(value)
          .sort()
          .map((key) => `${JSON.stringify(key)}:${canonical(value[key])}`)
          .join(",")}}`
      : JSON.stringify(value)

test("a signature covers the canonical bytes the signing cases name", () => {
  assert.ok(vectors.signing.length > 0)
  for (const { name, value, canonical: expected } of vectors.signing)
    assert.equal(canonical(value), expected, name)
})

const framed = (domain, body) => {
  const length = (bytes) => {
    const out = Buffer.alloc(8)
    out.writeBigUInt64BE(BigInt(bytes.length))
    return out
  }
  const head = Buffer.from(domain, "utf8")
  const tail = Buffer.from(body, "utf8")
  return Buffer.concat([length(head), head, length(tail), tail])
}

test("node signs the rich view to the known Ed25519 answer and checks it", () => {
  const { case: name, seed, domain, public: publicKey, signature } = vectors.knownAnswer
  const { canonical: body, value } = vectors.signing.find((entry) => entry.name === name)
  assert.equal(canonical(value), body)
  const key = createPrivateKey({
    key: Buffer.concat([
      Buffer.from("302e020100300506032b657004220420", "hex"),
      Buffer.from(seed, "hex"),
    ]),
    format: "der",
    type: "pkcs8",
  })
  const message = framed(domain, body)
  assert.equal(sign(null, message, key).toString("base64url"), signature)
  const exported = createPublicKey(key).export({ format: "jwk" })
  assert.equal(exported.x, publicKey)
  assert.ok(
    verify(null, message, createPublicKey(key), Buffer.from(signature, "base64url")),
  )
  assert.ok(
    !verify(
      null,
      framed("nessa-enterprise-rotation/v1", body),
      createPublicKey(key),
      Buffer.from(signature, "base64url"),
    ),
  )
})

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("base64url")

test("node rebuilds every caller proof claim from its canonical bytes", () => {
  assert.ok(vectors.callerProofs.length >= 9)
  const claims = new Set()
  for (const { name, value, canonical: body, claim } of vectors.callerProofs) {
    assert.equal(value.tag, "nessa-enterprise-caller/v1", name)
    assert.equal(canonical(value), body, name)
    assert.equal(sha256(Buffer.from(body, "utf8")), claim, name)
    claims.add(claim)
  }
  assert.equal(claims.size, vectors.callerProofs.length)
})

test("node rebuilds every admin intent from its change and revision", () => {
  assert.ok(vectors.adminIntents.length >= 5)
  const intents = new Set()
  for (const entry of vectors.adminIntents) {
    const { name, enterprise, audience, change, expectedRevision, intent } = entry
    const body = canonical({
      tag: "nessa-enterprise-admin-intent/v1",
      enterprise,
      audience,
      change,
    })
    assert.equal(body, entry.canonical, name)
    const revision = Buffer.alloc(8)
    revision.writeBigUInt64BE(BigInt(expectedRevision))
    assert.equal(
      sha256(Buffer.concat([Buffer.from(body, "utf8"), revision])),
      intent,
      name,
    )
    intents.add(intent)
  }
  assert.equal(intents.size, vectors.adminIntents.length)
})

test("node rebuilds every request digest from the frame without its proof", () => {
  assert.ok(vectors.requestDigests.length >= 3)
  const digests = new Set()
  for (const entry of vectors.requestDigests) {
    const body = canonical(entry.value)
    assert.equal(body, entry.canonical, entry.name)
    assert.equal(sha256(Buffer.from(body, "utf8")), entry.request, entry.name)
    assert.equal("proof" in entry.value, false, entry.name)
    digests.add(entry.request)
  }
  assert.equal(digests.size, vectors.requestDigests.length)
})

function crockfordBase32(bytes) {
  const alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
  let out = ""
  let acc = 0
  let bits = 0
  for (const byte of bytes) {
    acc = (acc << 8) | byte
    bits += 8
    while (bits >= 5) {
      bits -= 5
      out += alphabet[(acc >> bits) & 0x1f]
    }
  }
  if (bits > 0) {
    out += alphabet[(acc << (5 - bits)) & 0x1f]
  }
  return out
}

test("node rebuilds every invite token, invite ref and fingerprint", () => {
  assert.ok(vectors.inviteTokens.length >= 4)
  const fingerprints = new Set()
  for (const entry of vectors.inviteTokens) {
    const body = canonical(entry.body)
    assert.equal(body, entry.canonical, entry.name)
    assert.equal(
      `NESSA-INVITE-1.${Buffer.from(body, "utf8").toString("base64url")}`,
      entry.token,
      entry.name,
    )
    const refHash = createHash("sha256")
      .update(Buffer.from("nessa-invite-ref/v1", "utf8"))
      .update(Buffer.from(entry.body.invite, "utf8"))
      .digest()
    assert.equal(crockfordBase32(refHash.subarray(0, 16)), entry.inviteRef, entry.name)
    const fpHash = createHash("sha256")
      .update(Buffer.from("nessa-invite-fingerprint/v1", "utf8"))
      .update(Buffer.from(entry.body.enterprise, "utf8"))
      .update(Buffer.from(entry.body.viewKey, "base64url"))
      .update(Buffer.from(entry.body.authority.tlsRootSha256, "base64url"))
      .digest()
    const raw = crockfordBase32(fpHash.subarray(0, 10))
    const fp = `${raw.slice(0, 4)}-${raw.slice(4, 8)}-${raw.slice(8, 12)}-${raw.slice(12, 16)}`
    assert.equal(fp, entry.fingerprint, entry.name)
    fingerprints.add(fp)
  }
  assert.equal(fingerprints.size, vectors.inviteTokens.length)
})
