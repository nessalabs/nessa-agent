#!/usr/bin/env node
/**
 * Validate protocol SSOT: manifest refs, schema files, fixtures, generated types.
 */
import Ajv2020 from "ajv/dist/2020.js"
import addFormats from "ajv-formats"
import { execSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, relative } from "node:path"
import { isDeepStrictEqual } from "node:util"
import { fileURLToPath } from "node:url"
import { protocolOutputs } from "./product-protocol/outputs.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const protocolDir = join(root, "protocol")
const failures = []

function rel(path) {
  return relative(root, path)
}

function fail(file, rule) {
  failures.push(`${rel(file)}: ${rule}`)
}

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"))
}

const manifestPath = join(protocolDir, "manifest.json")
if (!existsSync(manifestPath)) {
  fail(manifestPath, "protocol manifest missing")
  process.exit(1)
}

const manifest = readJson(manifestPath)
const ajv = new Ajv2020({ allErrors: true, strict: false, validateSchema: false })
addFormats(ajv)

const schemaDir = join(protocolDir, "schemas/v1")
const loadOrder = [
  "common.json",
  "frames.json",
  "shortcuts.json",
  "server.json",
  "export.json",
]
for (const name of loadOrder) {
  const path = join(schemaDir, name)
  if (!existsSync(path)) continue
  try {
    ajv.addSchema(readJson(path))
  } catch (error) {
    fail(path, `invalid schema JSON: ${error.message}`)
  }
}

for (const [name, path] of Object.entries(manifest.schemas ?? {})) {
  const full = join(protocolDir, path)
  if (!existsSync(full)) fail(full, `manifest.schemas.${name} missing`)
}

for (const [method, spec] of Object.entries(manifest.methods ?? {})) {
  for (const slot of ["params", "result"]) {
    const ref = spec[slot]
    if (ref === null) continue
    if (!ref) {
      fail(manifestPath, `method ${method} missing ${slot} ref`)
      continue
    }
    const file = join(protocolDir, ref.split("#")[0])
    if (!existsSync(file))
      fail(manifestPath, `method ${method} ${slot} ref not found: ${ref}`)
  }
}

for (const [event, spec] of Object.entries(manifest.events ?? {})) {
  const ref = spec.payload
  const file = join(protocolDir, ref.split("#")[0])
  if (!existsSync(file))
    fail(manifestPath, `event ${event} payload ref not found: ${ref}`)
}

const fixtureDir = join(protocolDir, "fixtures/v1")
const fixtureSpecs = [
  {
    file: "server-health-res.json",
    validate: (doc) => {
      const frame = ajv.getSchema("nessa://protocol/v1/frames.json#/$defs/ResFrame")
      if (!frame?.(doc)) return frame?.errors
      const payload = ajv.getSchema("nessa://protocol/v1/server.json#/$defs/HealthResult")
      return payload?.(doc.payload) ? null : payload?.errors
    },
  },
]

for (const { file, validate } of fixtureSpecs) {
  const path = join(fixtureDir, file)
  if (!existsSync(path)) {
    fail(path, "fixture missing")
    continue
  }
  const doc = readJson(path)
  const errors = validate(doc)
  if (errors) fail(path, `fixture failed validation: ${JSON.stringify(errors)}`)
}

ajv.addSchema(readJson(join(protocolDir, "product/v1.json")))
const validateProvider = ajv.compile(readJson(join(protocolDir, "providers/v1.json")))
const providerVectors = join(protocolDir, "providers/vectors.json")
const { frames, content, assembly } = readJson(providerVectors)
const validateContent = ajv.getSchema("nessa://protocol/providers/v1#/$defs/content")
for (const { name, valid, value } of content) {
  if (validateContent(value) !== valid) fail(providerVectors, name)
}
for (const { name, valid, frame } of frames) {
  if (validateProvider(frame) !== valid) fail(providerVectors, name)
}

const chunks = assembly.parts.map((part) => {
  const { frame } = frames.find(({ name }) => name === part)
  return Buffer.from(frame.body.data, "hex")
})
const assembled = JSON.parse(
  new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(chunks)),
)
const expectedContent = content.find(({ name }) => name === assembly.content)
if (!isDeepStrictEqual(assembled, expectedContent.value))
  fail(providerVectors, "assembled content")

ajv.addSchema(readJson(join(protocolDir, "providers/mcp/v1.json")))
const mcpProviderVectors = join(protocolDir, "providers/mcp/vectors.json")
for (const { name, def, valid, value } of readJson(mcpProviderVectors).vectors) {
  const validate = ajv.getSchema(`nessa://protocol/providers/mcp/v1#/$defs/${def}`)
  if (!validate || validate(value) !== valid) fail(mcpProviderVectors, name)
}

const generatedFiles = Object.values(protocolOutputs)

const tempDir = mkdtempSync(join(tmpdir(), "nessa-protocol-check-"))
try {
  const env = {
    ...process.env,
    ...Object.fromEntries(
      generatedFiles.map(({ path, envKey }) => [envKey, join(tempDir, path)]),
    ),
  }
  execSync("node scripts/generate-protocol-types.mjs", {
    cwd: root,
    stdio: "pipe",
    env,
  })

  for (const { path, envKey } of generatedFiles) {
    const target = join(root, path)
    if (!existsSync(target)) {
      fail(target, "generated output missing — run pnpm protocol:generate")
      continue
    }
    const before = readFileSync(target, "utf8")
    const expected = readFileSync(env[envKey], "utf8")
    if (before !== expected) {
      fail(target, "generated output stale — run pnpm protocol:generate and commit")
    }
  }
} finally {
  rmSync(tempDir, { recursive: true, force: true })
}

if (failures.length > 0) {
  console.error("protocol check failed:\n")
  for (const line of failures) console.error(`  ${line}`)
  process.exit(1)
}

console.log("protocol check passed")
