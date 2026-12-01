/** Validate product fixtures and generated Rust/TypeScript contract consistency. */
import {
  applyCoreWireBounds,
  coreWireContract,
} from "./product-protocol/core-contract.mjs"
import Ajv2020 from "ajv/dist/2020.js"
import { readFileSync } from "node:fs"
import { spawnSync } from "node:child_process"
import { fileURLToPath } from "node:url"

const root = fileURLToPath(new URL("../", import.meta.url))
const read = (name) =>
  JSON.parse(
    readFileSync(new URL(`../protocol/product/${name}`, import.meta.url), "utf8"),
  )
const schema = applyCoreWireBounds(read("v1.json"), coreWireContract(root))
const manifest = read("manifest.json")
const ajv = new Ajv2020({ allErrors: true, strict: false })
ajv.addKeyword({
  keyword: "x-utf8MaxBytes",
  type: "string",
  schemaType: "number",
  validate: (limit, value) => Buffer.byteLength(value, "utf8") <= limit,
})
// What one message's images may weigh together. `maxItems` bounds how many
// there are and `ImageAttachment.size` how heavy one is; neither says this.
ajv.addKeyword({
  keyword: "x-maxTotalBytes",
  type: "array",
  schemaType: "number",
  validate: (limit, value) =>
    value.reduce((total, item) => total + (Number(item?.size) || 0), 0) <= limit,
})
ajv.addSchema(schema)
for (const [method, spec] of Object.entries(manifest.methods)) {
  if (
    !spec ||
    typeof spec !== "object" ||
    Array.isArray(spec) ||
    !Object.hasOwn(spec, "params")
  )
    throw new Error(`Product method ${method} must declare params`)
  if (spec.params !== null && !schema.$defs[spec.params])
    throw new Error(`Missing product schema: ${spec.params}`)
}
for (const name of Object.values(manifest.events).filter(Boolean)) {
  if (!schema.$defs[name]) throw new Error(`Missing product schema: ${name}`)
}
for (const [name, fixture] of Object.entries(read("fixtures.json"))) {
  const validate = ajv.getSchema(`${schema.$id}#/$defs/${name}`)
  if (!validate?.(fixture))
    throw new Error(`Invalid ${name} fixture: ${JSON.stringify(validate?.errors)}`)
}
const validateLifecycle = ajv.getSchema(`${schema.$id}#/$defs/ConversationLifecycle`)
for (const invalid of [
  { phase: "failed" },
  { phase: "starting", failure: { code: "provider", message: "failed" } },
  { phase: "failed", failure: { code: "provider", message: "😀".repeat(513) } },
  {
    phase: "attached",
    evidenceFailure: { code: "audit", message: "😀".repeat(513) },
  },
  {
    phase: "attached",
    evidenceFailure: { code: "provider", message: "failed" },
  },
]) {
  if (validateLifecycle(invalid))
    throw new Error("Product conversation lifecycle accepts contradictory fields")
}
if (
  !validateLifecycle({
    phase: "failed",
    failure: { code: "provider", message: "😀".repeat(512) },
  })
)
  throw new Error("Product conversation lifecycle rejects an exact UTF-8 bound")
if (
  !validateLifecycle({
    phase: "attached",
    evidenceFailure: { code: "audit", message: "😀".repeat(512) },
  })
)
  throw new Error("Product lifecycle evidence rejects an exact UTF-8 bound")
{
  const changesFixtures = read("fixtures.json")
  const listed = changesFixtures.ChangesReadResult
  const guide = changesFixtures.ChangesGuideReadResult.guide
  const flow = guide.overview.flow
  const modified = listed.files[0]
  const listedWithoutVersion = Object.fromEntries(
    Object.entries(listed).filter(([field]) => field !== "version"),
  )
  for (const [name, valid, invalid] of [
    [
      "ChangesReadResult",
      [
        listed,
        { ...listed, next: 1 },
        { state: "moved" },
        { state: "notRepository" },
        { state: "folderMissing" },
      ],
      [
        { state: "ready" },
        listedWithoutVersion,
        { ...listed, offset: undefined },
        { state: "elsewhere", version: listed.version },
        { state: "moved", next: 1 },
        { ...listed, state: "notRepository" },
      ],
    ],
    [
      "ChangesFileResult",
      [
        changesFixtures.ChangesFileResult,
        { state: "ready", size: 0, offset: 0, data: "" },
        { state: "binary" },
        { state: "changed" },
        { state: "missing" },
        { state: "tooLarge", limit: 524288 },
      ],
      [
        { state: "ready" },
        { state: "ready", size: 1, offset: 0 },
        { state: "binary", data: "" },
        { state: "changed", size: 1 },
        { state: "tooLarge" },
        { ...changesFixtures.ChangesFileResult, limit: 524288 },
        { state: "tooLarge", limit: 1 },
        { state: "ready", size: 524289, offset: 0, data: "" },
      ],
    ],
    [
      "ChangedFile",
      [
        modified,
        { ...modified, status: "renamed", oldPath: "old.rs" },
        { ...modified, status: "added", oldBlob: null },
        {
          ...modified,
          status: "added",
          oldBlob: null,
          newBlob: null,
          largeStamp: "2000000:1",
        },
        { ...modified, status: "deleted", newBlob: null },
        { ...modified, status: "submodule", oldBlob: null },
        { ...modified, status: "submodule", newBlob: null },
        { ...modified, status: "submodule", oldPath: "old/sm" },
        { ...modified, status: "submodule", oldBlob: null, newBlob: null },
        { ...modified, path: "a/.b/c.." },
        { ...modified, newBlob: null, largeStamp: "2000000:1" },
      ],
      [
        { ...modified, status: "renamed" },
        { ...modified, oldPath: "old.rs" },
        { ...modified, status: "added" },
        { ...modified, oldBlob: null },
        { ...modified, status: "deleted" },
        { ...modified, largeStamp: "2000000:1" },
        { ...modified, status: "deleted", newBlob: null, largeStamp: "2000000:1" },
        { ...modified, status: "added", oldBlob: null, largeStamp: "2000000:1" },
        { ...modified, path: "nested/" },
        { ...modified, path: "/abs" },
        { ...modified, newBlob: null },
        { ...modified, status: "added", oldBlob: null, newBlob: null },
        { ...modified, status: "renamed", oldPath: "old.rs", newBlob: null },
        { ...modified, path: "a/../../etc/x" },
        { ...modified, path: "./a" },
        { ...modified, path: "a//b" },
        { ...modified, path: "a/." },
        { ...modified, path: "a".repeat(1025) },
      ],
    ],
    [
      "ChangeFlow",
      [flow, { unchanged: "No new calls." }],
      [
        {},
        { before: flow.before },
        { ...flow, unchanged: "x" },
        { after: flow.after, unchanged: "x" },
      ],
    ],
    [
      "ChangesGuideReadResult",
      [changesFixtures.ChangesGuideReadResult, {}, { root: "/r" }],
      [
        { root: "/r", guide: changesFixtures.ChangesGuideReadResult.guide },
        { guide, version: listed.version },
        { version: listed.version },
      ],
    ],
    [
      "ChangeGuide",
      [
        guide,
        { ...guide, smaller: { ...guide.smaller, rest: { label: "Other files" } } },
        {
          ...guide,
          smaller: { ...guide.smaller, groups: [], rest: { label: "Other files" } },
        },
      ],
      [
        { ...guide, overview: { ...guide.overview, points: ["a", "b"] } },
        { ...guide, overview: { ...guide.overview, title: "😀".repeat(81) } },
        { ...guide, smaller: null },
        { ...guide, smaller: { ...guide.smaller, rest: {} } },
        { ...guide, smaller: { ...guide.smaller, rest: { label: "" } } },
        { ...guide, smaller: { ...guide.smaller, groups: [] } },
      ],
    ],
  ]) {
    const validate = ajv.getSchema(`${schema.$id}#/$defs/${name}`)
    for (const value of valid)
      if (!validate(value))
        throw new Error(
          `${name} rejects ${JSON.stringify(value)}: ${JSON.stringify(validate.errors)}`,
        )
    for (const value of invalid)
      if (validate(value)) throw new Error(`${name} accepts ${JSON.stringify(value)}`)
  }
  const defs = schema.$defs
  const frame = schema["x-frameBytes"].maxPayloadBytes
  const ascii = (node) =>
    node.contentEncoding === "base64" ||
    (typeof node.pattern === "string" &&
      /^\^(?:\[(?:0-9|a-f|a-z|A-Z|_|-)+\]|[0-9a-zA-Z:_-]|\{\d+(?:,\d*)?\}|[+*?|()])*\$$/.test(
        node.pattern,
      ))
  const worst = (node, without = new Set(), rows = Infinity) => {
    if (node.$ref) return worst(defs[node.$ref.split("/").pop()], without, rows)
    if (node.const !== undefined) return JSON.stringify(node.const).length
    if (node.enum)
      return Math.max(...node.enum.map((value) => JSON.stringify(value).length))
    const types = [node.type].flat()
    const each = types.map((type) => {
      if (type === "null") return 4
      if (type === "boolean") return 5
      if (type === "integer")
        return Math.max(
          String(node.maximum ?? 2n ** 64n - 1n).length,
          String(node.minimum ?? -(2n ** 63n)).length,
        )
      if (type === "string") {
        const length = Math.min(
          node.maxLength ?? Infinity,
          node["x-utf8MaxBytes"] ?? Infinity,
        )
        return 2 + (ascii(node) ? node.maxLength : 6 * length)
      }
      if (type === "array")
        return 2 + Math.min(node.maxItems ?? Infinity, rows) * (worst(node.items) + 1)
      if (type === "object")
        return Object.entries(node.properties ?? {})
          .filter(([key]) => !without.has(key))
          .reduce(
            (sum, [key, value]) => sum + key.length + 4 + worst(value, new Set(), rows),
            2,
          )
      throw new Error(`No worst-case size for ${JSON.stringify(node)}`)
    })
    return Math.max(...each)
  }
  const page = defs.ChangesReadResult["x-maxEncodedBytes"]
  for (const name of ["ChangesReadResult", "ChangesFileResult", "ChangesGuideReadResult"])
    if (defs[name]["x-maxEncodedBytes"] !== page || page > frame - 4096)
      throw new Error(`${name} must be cut at the same page size, well inside the frame`)
  if (worst(defs.ChangesFileResult) > page)
    throw new Error("A changes.file range can be larger than a page")
  if (worst(defs.ChangesReadResult, new Set(), 1) > page)
    throw new Error(
      `A changes.read page cannot always hold one row: ${worst(defs.ChangesReadResult, new Set(), 1)}`,
    )
  if (worst(defs.ChangesGuideSetParams, new Set(["guide"])) + page > frame)
    throw new Error(
      "A guide that fits a changes.guide.read answer may not fit a changes.guide.set request",
    )
}
const validateAuth = ajv.getSchema(`${schema.$id}#/$defs/SessionAuthenticateParams`)
const auth = read("fixtures.json").SessionAuthenticateParams
const head = read("fixtures.json").ConversationRecordsHeadParams
const page = read("fixtures.json").ConversationRecordsPageParams
const validateRecordHead = ajv.getSchema(
  `${schema.$id}#/$defs/ConversationRecordsHeadParams`,
)
const validateRecordPage = ajv.getSchema(
  `${schema.$id}#/$defs/ConversationRecordsPageParams`,
)
for (const invalid of [
  { ...head, accessEpoch: "0" },
  { ...head, accessEpoch: "03" },
  { ...head, receiverId: "😀".repeat(33) },
  { ...head, foreign: "receiver" },
]) {
  if (validateRecordHead(invalid))
    throw new Error("Record head accepts invalid selector or epoch")
}
for (const invalid of [
  { ...page, request: { ...page.request, maxRecords: 0 } },
  { ...page, request: { ...page.request, maxRecords: 17 } },
  { ...page, request: { ...page.request, maxPayloadBytes: 65_547 } },
  { ...page, request: { ...page.request, target: "01" } },
]) {
  if (validateRecordPage(invalid)) throw new Error("Record page accepts invalid bounds")
}
const authWithoutSurface = { ...auth }
delete authWithoutSurface.surface
for (const invalid of [
  { ...auth, credential: "" },
  { ...auth, client: { id: "fixture", role: "admin" } },
  { ...auth, nonce: "x".repeat(257) },
  authWithoutSurface,
  { ...auth, surface: { kind: "phone", instance: "fixture-window" } },
  { ...auth, surface: { kind: "panel", instance: "" } },
  { ...auth, surface: { kind: "panel", instance: "x".repeat(257) } },
  { ...auth, surface: { kind: "panel", instance: "fixture-window", role: "admin" } },
]) {
  if (validateAuth(invalid))
    throw new Error("Product auth schema accepts invalid fixture")
}
// The list's bounds: what a row may say, how many rows there are, and that
// what a summary has not got is null rather than an empty string.
const validateList = ajv.getSchema(`${schema.$id}#/$defs/ConversationListResult`)
const listed = read("fixtures.json").ConversationListResult
const row = listed.conversations[0]
for (const invalid of [
  { complete: true, conversations: [row], serverNowMs: undefined },
  { complete: true, conversations: [{ ...row, title: "" }] },
  {
    complete: true,
    conversations: [{ ...row, plan: { completed: 1, inProgress: 0, total: 257 } }],
  },
  { complete: true, conversations: [{ ...row, plan: { completed: 1, total: 4 } }] },
  { complete: true, conversations: [{ ...row, preview: "" }] },
  { complete: true, conversations: [{ ...row, title: "😀".repeat(65) }] },
  { complete: true, conversations: [{ ...row, preview: "😀".repeat(129) }] },
  { complete: true, conversations: [{ ...row, archived: undefined }] },
  { complete: true, conversations: [{ ...row, unread: 1 }] },
  { complete: true, conversations: Array.from({ length: 501 }, () => row) },
  // Whether the bound left any out is always said.
  { conversations: [row] },
  { complete: "yes", conversations: [row] },
]) {
  if (
    validateList(
      JSON.parse(JSON.stringify({ serverNowMs: listed.serverNowMs, ...invalid })),
    )
  )
    throw new Error("Product conversation list accepts an out-of-bounds row")
}
if (
  !validateList({
    conversations: [{ ...row, title: "😀".repeat(64), preview: "😀".repeat(128) }],
    complete: false,
    serverNowMs: listed.serverNowMs,
  })
)
  throw new Error("Product conversation list rejects an exact UTF-8 bound")
// The view's title follows the list's bounds: null before anything was said,
// never an empty string, never over the byte bound.
const validateView = ajv.getSchema(`${schema.$id}#/$defs/ConversationView`)
const view = read("fixtures.json").ConversationView
for (const invalid of [
  { ...view, title: "" },
  { ...view, title: "😀".repeat(65) },
  { ...view, title: undefined },
]) {
  if (validateView(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation view accepts an invalid title")
}
if (!validateView({ ...view, title: null }))
  throw new Error("Product conversation view rejects a null title")
if (validateView(JSON.parse(JSON.stringify({ ...view, model: undefined }))))
  throw new Error("Product conversation view accepts a missing model")
if (validateView({ ...view, model: "" }))
  throw new Error("Product conversation view accepts an empty model")
// The artifacts a view lists: required, at most 64, each closed and bounded.
const artifact = view.artifacts[0]
const artifactName = "😀".repeat(63) + "abc"
for (const valid of [
  { ...view, artifacts: [] },
  { ...view, artifacts: Array(64).fill(artifact) },
  { ...view, artifacts: [{ ...artifact, executionId: undefined }] },
  { ...view, artifacts: [{ ...artifact, name: artifactName, size: 67108864 }] },
]) {
  if (!validateView(JSON.parse(JSON.stringify(valid))))
    throw new Error("Product conversation view rejects a bounded artifact list")
}
for (const invalid of [
  { ...view, artifacts: undefined },
  { ...view, artifacts: Array(65).fill(artifact) },
  { ...view, artifacts: [{ ...artifact, name: `${artifactName}d` }] },
  { ...view, artifacts: [{ ...artifact, name: "" }] },
  { ...view, artifacts: [{ ...artifact, size: 0 }] },
  { ...view, artifacts: [{ ...artifact, size: 67108865 }] },
  { ...view, artifacts: [{ ...artifact, digest: "sha256:00" }] },
  { ...view, artifacts: [{ ...artifact, lease: "x".repeat(129) }] },
  { ...view, artifacts: [{ ...artifact, path: "/outbox/1" }] },
]) {
  if (validateView(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation view accepts an invalid artifact")
}
// The notes a view lists: required, at most 64, each closed and bounded,
// its turn and its retirement named only by the fields that carry them.
const note = view.notes[0]
for (const valid of [
  { ...view, notes: [] },
  { ...view, notes: Array(64).fill(note) },
  {
    ...view,
    notes: [
      {
        ...note,
        executionId: undefined,
        afterExecutionId: undefined,
        deliveryState: "pending",
      },
    ],
  },
  {
    ...view,
    notes: [
      {
        ...note,
        executionId: undefined,
        deliveryState: "retired",
        retiredReason: "permission_lost",
      },
    ],
  },
  {
    ...view,
    notes: [
      {
        ...note,
        delivery: "record_only",
        deliveryState: "recorded",
        executionId: undefined,
      },
    ],
  },
  {
    ...view,
    notes: [
      {
        ...note,
        text: "x".repeat(8192),
        author: { kind: "owner", surface: "x".repeat(256) },
      },
    ],
  },
]) {
  if (!validateView(JSON.parse(JSON.stringify(valid))))
    throw new Error("Product conversation view rejects a bounded note list")
}
for (const invalid of [
  { ...view, notes: undefined },
  { ...view, notes: Array(65).fill(note) },
  { ...view, notes: [{ ...note, text: "" }] },
  { ...view, notes: [{ ...note, text: "x".repeat(8193) }] },
  { ...view, notes: [{ ...note, deliveryState: "delivered" }] },
  { ...view, notes: [{ ...note, retiredReason: "stale" }] },
  { ...view, notes: [{ ...note, author: { kind: "app", surface: "phone" } }] },
  { ...view, notes: [{ ...note, author: { kind: "owner" } }] },
  { ...view, notes: [{ ...note, author: undefined }] },
  { ...view, notes: [{ ...note, policyRevision: 3 }] },
]) {
  if (validateView(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation view accepts an invalid note")
}
// Records this read could not apply: required, at most 32, each a decimal
// position and, when present, the turn the line follows.
const gap = { id: "12", afterExecutionId: "run-0" }
for (const valid of [
  { ...view, unreadable: [] },
  {
    ...view,
    unreadable: Array.from({ length: 32 }, (_, index) => ({ id: String(index) })),
  },
  { ...view, unreadable: [{ id: "0" }] },
  { ...view, unreadable: [gap] },
  { ...view, unreadable: [{ id: "9".repeat(20) }] },
]) {
  if (!validateView(JSON.parse(JSON.stringify(valid))))
    throw new Error("Product conversation view rejects a bounded unreadable list")
}
for (const invalid of [
  { ...view, unreadable: undefined },
  {
    ...view,
    unreadable: Array.from({ length: 33 }, (_, index) => ({ id: String(index) })),
  },
  { ...view, unreadable: [{ id: "01" }] },
  { ...view, unreadable: [{ id: "" }] },
  { ...view, unreadable: [{ id: "x" }] },
  { ...view, unreadable: [{ ...gap, report: true }] },
  { ...view, unreadable: [{ id: "12", afterExecutionId: "" }] },
]) {
  if (validateView(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation view accepts an invalid unreadable record")
}
// Past 32 gaps the list stays at 32 and the view says it was cut.
for (const valid of [
  { ...view, unreadableTruncated: false },
  { ...view, unreadableTruncated: true },
]) {
  if (!validateView(JSON.parse(JSON.stringify(valid))))
    throw new Error("Product conversation view rejects unreadableTruncated")
}
for (const invalid of [
  { ...view, unreadableTruncated: undefined },
  { ...view, unreadableTruncated: "true" },
  { ...view, unreadableTruncated: 1 },
]) {
  if (validateView(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation view accepts an invalid unreadableTruncated")
}
// A deadline's dueAtMs and the view's serverNowMs are compared in a client's
// numbers, so both stop at the largest integer a client reads exactly.
const validateDeadline = ajv.getSchema(
  `${schema.$id}#/$defs/ConversationPermissionDeadline`,
)
const deadline = {
  waitMs: 30000,
  dueAtMs: Number.MAX_SAFE_INTEGER,
  effect: "deny",
  reason: "No human answered in time.",
  stopsTurn: false,
}
if (!validateDeadline(deadline))
  throw new Error("Product permission deadline rejects the largest exact dueAtMs")
if (validateDeadline({ ...deadline, dueAtMs: Number.MAX_SAFE_INTEGER + 1 }))
  throw new Error(
    "Product permission deadline accepts a dueAtMs a client cannot read exactly",
  )
// Only a refusal can stop the turn.
if (!validateDeadline({ ...deadline, stopsTurn: true }))
  throw new Error("Product permission deadline rejects a refusal that stops the turn")
if (validateDeadline({ ...deadline, effect: "allow", stopsTurn: true }))
  throw new Error("Product permission deadline accepts an allow that stops the turn")
// The reason is a sentence the client shows: not blank, no control characters.
for (const reason of [" ", "\u3000\t", "denied\nlater", "denied\u0085", "denied\u007f"]) {
  if (validateDeadline({ ...deadline, reason }))
    throw new Error(
      "Product permission deadline accepts a blank or control-character reason",
    )
}
if (!validateDeadline({ ...deadline, reason: " Denied — nobody answered. " }))
  throw new Error("Product permission deadline rejects a padded sentence")
// A tool's MCP identity and structured result: optional, bounded, and closed.
const validateTool = ajv.getSchema(`${schema.$id}#/$defs/ConversationTool`)
const tool = {
  executionId: "run",
  toolId: "call",
  title: "mcp.charts.show",
  kind: "execute",
  status: "completed",
  details: "Two rows.",
  input: "",
  nativeHooks: "off",
}
const mcpName = "😀".repeat(32)
for (const valid of [
  tool,
  { ...tool, mcp: { server: mcpName, tool: mcpName } },
  {
    ...tool,
    mcp: { server: "charts", tool: "show", resourceUri: `ui://${"😀".repeat(510)}abc` },
  },
  { ...tool, structuredContent: "😀".repeat(4096) },
]) {
  if (!validateTool(valid))
    throw new Error("Product conversation tool rejects a bounded MCP result")
}
for (const invalid of [
  { ...tool, mcp: { server: "", tool: "show" } },
  { ...tool, mcp: { server: "charts" } },
  { ...tool, mcp: { server: `${mcpName}a`, tool: "show" } },
  {
    ...tool,
    mcp: { server: "charts", tool: "show", resourceUri: `ui://${"😀".repeat(510)}abcd` },
  },
  { ...tool, mcp: { server: "charts", tool: "show", resourceUri: "" } },
  { ...tool, mcp: { server: "charts", tool: "show", other: "x" } },
  { ...tool, structuredContent: `${"😀".repeat(4096)}a` },
  { ...tool, structuredContent: { rows: 2 } },
]) {
  if (validateTool(invalid))
    throw new Error("Product conversation tool accepts an out-of-bounds MCP result")
}
const validateListParams = ajv.getSchema(`${schema.$id}#/$defs/ConversationListParams`)
for (const invalid of [{ archived: "yes" }, { archived: true, cursor: "x" }]) {
  if (validateListParams(invalid))
    throw new Error("Product conversation list accepts invalid params")
}
// Observation pages are the catalogue bound, not a larger list. A page that
// omits `complete`, or that carries more rows than the schema allows, is not
// a pass. An unfinished page may omit its cursor; that is not exhaustion.
const validateObserve = ajv.getSchema(`${schema.$id}#/$defs/ConversationObserveResult`)
const validateObserveParams = ajv.getSchema(
  `${schema.$id}#/$defs/ConversationObserveParams`,
)
const pageMax = schema.$defs.ConversationObserveResult.properties.conversations.maxItems
const observeCursor = {
  incarnation: "a".repeat(32),
  boundary: "7",
  creation: "7",
  id: row.conversationId,
}
if (
  !validateObserve({ conversations: [row], complete: false, cursor: observeCursor }) ||
  !validateObserve({ conversations: [row], complete: false }) ||
  !validateObserve({ conversations: [], complete: true }) ||
  !validateObserve({
    conversations: Array.from({ length: pageMax }, () => row),
    complete: false,
    cursor: observeCursor,
  })
)
  throw new Error("Product conversation observe rejects a catalogue page")
for (const invalid of [
  { conversations: [row] },
  { conversations: [row], complete: "yes" },
  {
    conversations: Array.from({ length: pageMax + 1 }, () => row),
    complete: false,
    cursor: observeCursor,
  },
  {
    conversations: [row],
    complete: false,
    cursor: { ...observeCursor, boundary: "01" },
  },
  {
    conversations: [row],
    complete: false,
    cursor: { ...observeCursor, id: "not-a-uuid" },
  },
]) {
  if (validateObserve(JSON.parse(JSON.stringify(invalid))))
    throw new Error("Product conversation observe accepts an ill-formed page")
}
if (
  !validateObserveParams({}) ||
  !validateObserveParams({ archived: false, cursor: observeCursor })
)
  throw new Error("Product conversation observe rejects a pass request")
if (
  validateObserveParams({ archived: true, cursor: { ...observeCursor, creation: "01" } })
)
  throw new Error("Product conversation observe accepts an ill-formed cursor")
for (const [name, fixture] of [
  ["ConversationArchiveParams", read("fixtures.json").ConversationArchiveParams],
  ["ConversationDeleteParams", read("fixtures.json").ConversationDeleteParams],
  ["ConversationRenameParams", read("fixtures.json").ConversationRenameParams],
]) {
  const validate = ajv.getSchema(`${schema.$id}#/$defs/${name}`)
  for (const invalid of [
    { ...fixture, requestId: "" },
    { ...fixture, requestId: "😀".repeat(65) },
    { ...fixture, conversationId: "not-a-uuid" },
    { ...fixture, reason: "because" },
  ]) {
    if (validate(invalid)) throw new Error(`Product ${name} accepts an invalid command`)
  }
}
const validateRename = ajv.getSchema(`${schema.$id}#/$defs/ConversationRenameParams`)
const rename = read("fixtures.json").ConversationRenameParams
for (const invalid of [
  { ...rename, title: "" },
  { ...rename, title: "😀".repeat(49) },
  { conversationId: rename.conversationId, requestId: rename.requestId },
]) {
  if (validateRename(invalid)) throw new Error("Product rename accepts an invalid title")
}
if (!validateRename({ ...rename, title: "😀".repeat(48) }))
  throw new Error("Product rename rejects a title at its bound")
// Conversation command correlation and bounds are part of the product contract.
const validateSend = ajv.getSchema(`${schema.$id}#/$defs/ConversationSendParams`)
const send = read("fixtures.json").ConversationSendParams
for (const invalid of [
  { ...send, requestId: "" },
  { ...send, requestId: "😀".repeat(65) },
  { ...send, executionId: "" },
  { ...send, text: "x".repeat(8193) },
  { ...send, executionId: "😀".repeat(65) },
  { ...send, text: "😀".repeat(2049) },
  { ...send, principalId: "untrusted-caller" },
]) {
  if (validateSend(invalid))
    throw new Error("Product conversation schema accepts invalid command")
}
const image = send.attachments[0]
const images = (count, size) => Array.from({ length: count }, () => ({ ...image, size }))
for (const invalid of [
  { ...send, attachments: images(11, 1) },
  { ...send, attachments: images(1, 5_242_881) },
  // Each image is within its own bound; together they are over the message's.
  { ...send, attachments: images(3, 4 * 1024 * 1024) },
]) {
  if (validateSend(invalid))
    throw new Error("Product conversation schema accepts oversized attachments")
}
// A linked file names a path and carries no bytes, so what the schema can
// refuse is the shape of the path. The gateway's domain refuses the rest.
const files = (paths) => paths.map((path) => ({ path }))
for (const invalid of [
  { ...send, files: files(["report.pdf"]) },
  { ...send, files: files(["./report.pdf"]) },
  { ...send, files: files([""]) },
  { ...send, files: files(["/tmp/a\nb.pdf"]) },
  { ...send, files: files(["/tmp/a\u0000b.pdf"]) },
  // C1 controls and DEL, which the gateway refuses with `char::is_control`.
  { ...send, files: files(["/tmp/a\u0085b.pdf"]) },
  { ...send, files: files(["/tmp/a\u009fb.pdf"]) },
  { ...send, files: files(["/tmp/a\u007fb.pdf"]) },
  // Components that do not survive being written as a URI.
  { ...send, files: files(["/tmp/"]) },
  { ...send, files: files(["/"]) },
  { ...send, files: files(["//tmp/a.pdf"]) },
  { ...send, files: files(["/tmp//a.pdf"]) },
  { ...send, files: files(["/tmp/."]) },
  { ...send, files: files(["/tmp/.."]) },
  { ...send, files: files(["/tmp/../etc/passwd"]) },
  { ...send, files: files(["/tmp/./a.pdf"]) },
  { ...send, files: files([`/${"a".repeat(4096)}`]) },
  // Over the bound in bytes while under it in code points, which is the only
  // case that tells the two apart: `maxLength` counts code points and takes
  // this, so `x-utf8MaxBytes` is the rule doing the work, and it has to be the
  // same rule the gateway applies.
  { ...send, files: files([`/${"\u0451".repeat(2048)}`]) },
  { ...send, files: files(Array.from({ length: 11 }, (_, i) => `/tmp/${i}.pdf`)) },
  { ...send, files: [{ path: "/tmp/a.pdf", name: "a.pdf" }] },
]) {
  if (validateSend(invalid))
    throw new Error(
      `Product conversation schema accepts an unusable file path: ${JSON.stringify(invalid.files)}`,
    )
}
for (const valid of [
  { ...send, executionId: "😀".repeat(64) },
  { ...send, requestId: "😀".repeat(64) },
  { ...send, text: "😀".repeat(2048) },
  { ...send, attachments: images(10, 1024 * 1024) },
  { ...send, files: [] },
  // Spaces, parentheses, quotes, and non-Latin names are ordinary file names.
  { ...send, files: files([`/tmp/it's a "report" (final) 100%.pdf`, "/tmp/отчёт.pdf"]) },
  // So are brackets and backslashes. The gateway hands the path to the agent
  // inside a markdown link and encodes both halves of that link down to an
  // allowlist, so nothing downstream depends on a path not holding one.
  {
    ...send,
    files: files(["/tmp/[draft] notes.pdf", "/tmp/a]b.pdf", "/tmp/back\\slash"]),
  },
  { ...send, files: files([`/${"a".repeat(4095)}`]) },
  // Exactly 4096 bytes and only 2049 code points: the bound is bytes.
  { ...send, files: files([`/${"\u0451".repeat(2047)}a`]) },
  // A leading dot is a hidden file and a name of three dots is a name.
  { ...send, files: files(["/Users/ada/.zshrc", "/Users/ada/...", "/tmp/a:b.pdf"]) },
  { ...send, files: files(Array.from({ length: 10 }, (_, i) => `/tmp/${i}.pdf`)) },
]) {
  if (!validateSend(valid))
    throw new Error(
      `Product conversation schema rejects exact UTF-8 bound: ${JSON.stringify(validateSend.errors)}`,
    )
}
// The agent a creation names is bounded like every other bounded string here:
// in UTF-8 bytes, not code units. Without that, a name of nine emoji is 18 code
// units and passes `maxLength`, while the gateway's own bound counts 36 bytes.
const validateCreate = ajv.getSchema(`${schema.$id}#/$defs/ConversationCreateParams`)
const create = read("fixtures.json").ConversationCreateParams
for (const invalid of [
  { ...create, agent: "" },
  { ...create, agent: "x".repeat(33) },
  { ...create, agent: "\u{1f600}".repeat(9) },
]) {
  if (validateCreate(invalid))
    throw new Error("Product conversation schema accepts invalid agent")
}
if (!validateCreate({ ...create, agent: "\u{1f600}".repeat(8) }))
  throw new Error(
    `Product conversation schema rejects exact UTF-8 bound: ${JSON.stringify(validateCreate.errors)}`,
  )
const validateReorder = ajv.getSchema(`${schema.$id}#/$defs/ConversationReorderParams`)
const reorder = read("fixtures.json").ConversationReorderParams
for (const invalid of [
  { ...reorder, executionIds: ["same", "same"] },
  { ...reorder, executionIds: [""] },
  { ...reorder, executionIds: Array.from({ length: 65 }, (_, i) => `e-${i}`) },
  { ...reorder, requestId: "" },
]) {
  if (validateReorder(invalid))
    throw new Error("Product reorder schema accepts invalid command")
}
if (!validateReorder({ ...reorder, executionIds: [] }))
  throw new Error("Empty queue order must be valid")
const contractTests = spawnSync(
  process.execPath,
  [
    "--test",
    "scripts/product-protocol/core-contract.test.mjs",
    "scripts/product-protocol/event-metadata.test.mjs",
    "scripts/product-protocol/phone-wire.test.mjs",
    "scripts/product-protocol/rust-wire-shapes.test.mjs",
    "scripts/product-protocol/protocol-generation.test.mjs",
    "scripts/product-protocol/surface-parity.test.mjs",
  ],
  { cwd: root, stdio: "inherit" },
)
if (contractTests.status !== 0) process.exit(contractTests.status ?? 1)
const result = spawnSync(
  process.execPath,
  ["scripts/generate-product-protocol.mjs", "--check"],
  { cwd: root, stdio: "inherit" },
)
if (result.status !== 0) process.exit(result.status ?? 1)
console.log("Product protocol schema, fixtures, and generated types match")

for (const name of ["AgentInstallOffer", "AgentInstallResult"]) {
  const fixture = read("fixtures.json")[name]
  const limit = schema.$defs[name].properties.version["x-utf8MaxBytes"]
  const validate = ajv.getSchema(`${schema.$id}#/$defs/${name}`)
  if (
    !validate({ ...fixture, version: "é".repeat(limit / 2) }) ||
    validate({ ...fixture, version: "é".repeat(limit / 2 + 1) })
  )
    throw new Error(`${name} must enforce its UTF-8 version boundary`)
}

const installParams = ajv.getSchema(`${schema.$id}#/$defs/AgentInstallParams`)
const requestIdLimit =
  schema.$defs.AgentInstallParams.properties.requestId["x-utf8MaxBytes"]
for (const requestId of [
  "",
  "x".repeat(requestIdLimit + 1),
  "é".repeat(Math.floor(requestIdLimit / 2)) + "x",
]) {
  if (installParams({ agent: "claude", requestId }))
    throw new Error("Installation schema accepts invalid invocation ID")
}
for (const requestId of [
  "x".repeat(requestIdLimit),
  "é".repeat(Math.floor(requestIdLimit / 2)),
  "\0".repeat(requestIdLimit),
  "\u007f".repeat(requestIdLimit),
  "\u0085".repeat(Math.floor(requestIdLimit / 2)),
]) {
  if (!installParams({ agent: "claude", requestId }))
    throw new Error("Installation schema rejects bounded invocation ID")
}
