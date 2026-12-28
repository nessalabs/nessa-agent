/** Generate the separate product profile from its JSON Schema. --check detects drift. */
import { readFileSync, writeFileSync, mkdirSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { format, resolveConfig } from "prettier"
import { spawnSync } from "node:child_process"
import {
  coreWireContract,
  applyCoreWireBounds,
} from "./product-protocol/core-contract.mjs"
import {
  derivePairingValues,
  pairingValueSchema,
} from "./product-protocol/pairing-values.mjs"
import { rustWireShapes } from "./product-protocol/rust-wire-shapes.mjs"
import { validateRefusedNulls } from "./product-protocol/rust-types.mjs"
import { eventAreas, placedByHand, shapeAreas } from "./product-protocol/areas.mjs"
import { gatewayMethodsRust } from "./product-protocol/gateway-methods.mjs"
import { rustContract } from "./product-protocol/rust-contract.mjs"
import { eventMetadataRules } from "./product-protocol/event-metadata.mjs"
import { pairingDirectory, productOutputs } from "./product-protocol/outputs.mjs"
import {
  heldPermissions,
  pairedPermissions,
  permissionsRust,
  permissionsTs,
} from "./product-protocol/permissions.mjs"
import { buildSurfaceCatalog } from "./product-protocol/surface-catalog.mjs"
import {
  answerShapes,
  answerShapesTypescript,
} from "./product-protocol/answer-shapes.mjs"
import { errorEnumsByMethod } from "./product-protocol/method-errors.mjs"
import { methodGroups, typescriptGroups } from "./product-protocol/method-groups.mjs"
import { methodFacts, typescriptMethodRules } from "./product-protocol/method-facts.mjs"
import { commonTimeLimits, ownedTimeLimits } from "./product-protocol/time-limits.mjs"
import {
  errorDetailShapes,
  ownErrorDetails,
  rustValues,
  sharedErrorEntries,
  sharedErrorFields,
  typescriptMethodMap,
  typescriptSharedErrors,
} from "./product-protocol/method-types.mjs"
import {
  appRightConversionsRust,
  appRights,
  appRightsIncludedTs,
  appRightsRust,
  publishAppRights,
} from "./product-protocol/app-rights.mjs"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const pairingValues = JSON.parse(
  readFileSync(resolve(root, `${pairingDirectory}/wire-values.json`), "utf8"),
)
const pairing = pairingValueSchema(pairingValues)
const schema = JSON.parse(readFileSync(resolve(root, productOutputs.schema), "utf8"))
const issueThreads = new Set([
  "IssueAssignment",
  "IssueEvent",
  "IssueDecision",
  "IssuesSetLeadParams",
  "IssuesSetHelperParams",
])
const commonDefs = JSON.parse(
  readFileSync(resolve(root, "protocol/schemas/v1/common.json"), "utf8"),
).$defs
const productKinds = schema.$defs?.ProductSurfaceKind
const commonKinds =
  commonDefs && Object.hasOwn(commonDefs, "SurfaceKind")
    ? commonDefs.SurfaceKind
    : undefined
if (
  !productKinds ||
  !Array.isArray(productKinds.enum) ||
  !commonKinds ||
  !Array.isArray(commonKinds.enum) ||
  JSON.stringify(productKinds.enum) !== JSON.stringify(commonKinds.enum)
)
  throw new Error(
    "ProductSurfaceKind must match protocol/schemas/v1/common.json SurfaceKind",
  )
/**
 * The admission lanes a method can wait in, each with its own capacity on
 * the gateway. `appCalls` is held by the conversation service, not by a
 * gateway pool; every other lane names one pool of `Admission`.
 */
const productLanes = [
  "requests",
  "controls",
  "recordReads",
  "appCalls",
  "deletions",
  "uploadBegins",
  "artifactReads",
  "changeReads",
]
const manifest = JSON.parse(
  readFileSync(resolve(root, "protocol/product/manifest.json"), "utf8"),
)
// Each method names its params schema and the grant Cedar is asked for.
// `grant: null` is a declaration that another owner admits the method.
const productMethods = methodCatalog(manifest.methods)
const rights = appRights(manifest)
const names = JSON.parse(
  readFileSync(resolve(root, "protocol/product/names.json"), "utf8"),
)
const permissions = {
  ...heldPermissions(names, manifest.methods),
  ...pairedPermissions(names, manifest.methods),
}
if (
  typeof manifest.handshakeMethod !== "string" ||
  !Object.hasOwn(productMethods, manifest.handshakeMethod)
)
  throw new Error("Product handshake method must name an owned manifest method")
const sharedErrors = sharedErrorEntries(manifest.sharedErrors)
const surfaceHints = JSON.parse(
  readFileSync(resolve(root, "protocol/product/surface-hints.json"), "utf8"),
)
const factTable = JSON.parse(
  readFileSync(resolve(root, "protocol/product/method-facts.json"), "utf8"),
)
for (const key of Object.keys(factTable))
  if (
    ![
      "methods",
      "sharedErrorDetails",
      "errorDetails",
      "errorGroups",
      "timeLimits",
    ].includes(key)
  )
    throw new Error(`Unknown key ${key} in protocol/product/method-facts.json`)
const errorFields = sharedErrorFields(
  factTable.sharedErrorDetails,
  sharedErrors,
  schema.$defs,
)
const errorEnums = errorEnumsByMethod(Object.keys(productMethods), schema.$defs)
const errorDetails = ownErrorDetails(factTable.errorDetails, schema.$defs, errorEnums)
const detailShapes = errorDetailShapes(errorDetails, factTable.methods)
const readyMethods = Object.keys(productMethods).filter(
  (method) => method !== manifest.handshakeMethod,
)
const ownedSchema = JSON.stringify(schema)
const core = coreWireContract(root)
applyCoreWireBounds(schema, core)
publishAppRights(schema, rights)
schema.$defs.SessionsListResult.properties.sharedSessionIds.maxItems =
  core.catalogue_max_entries
// Pairing identity, key and code widths have one owner: Auth's wire-values.json.
schema.$defs = derivePairingValues(schema, pairingValues).schema.$defs
schema.$defs.ConnectionReady.properties.grants.maxItems =
  schema["x-frameBytes"].maxPayloadBytes
let schemaOutput
if (JSON.stringify(schema) !== ownedSchema) {
  if (process.argv.includes("--check"))
    throw new Error("Product schema published bounds are stale")
  schemaOutput = await format(JSON.stringify(schema), {
    ...(await resolveConfig(resolve(root, "prettier.config.js"))),
    parser: "json",
  })
}

const commonLimits = commonTimeLimits(factTable.timeLimits)

// Timing is product policy, not a new wire field. The client must retain the
// correlation through both server phases; a timer above the runtime range wraps.
const timing = schema["x-passiveReadTiming"]
const passiveReadTiming = {}
for (const name of ["readTimeoutMs", "deliveryTimeoutMs"]) {
  if (
    !timing ||
    !Object.hasOwn(timing, name) ||
    !Number.isSafeInteger(timing[name]) ||
    timing[name] <= 0
  )
    throw new Error(`Invalid passive read timing: ${name}`)
  passiveReadTiming[name] = timing[name]
}
if (Object.keys(timing).length !== Object.keys(passiveReadTiming).length)
  throw new Error("Passive read timing has unknown fields")
passiveReadTiming.minRequestTimeoutMs =
  passiveReadTiming.readTimeoutMs +
  passiveReadTiming.deliveryTimeoutMs +
  commonLimits.travelMs
if (passiveReadTiming.minRequestTimeoutMs > 2_147_483_647)
  throw new Error("Passive request deadline exceeds the runtime timer range")

// How long an MCP App's calls can take the gateway, with one owner: every
// layer reads these generated values and spells none of them. What they cover,
// and what they do not, is stated once, in `mcpAppCallTiming`'s description
// below.
const appTiming = schema["x-mcpAppCallTiming"]
const mcpAppCallTiming = {}
for (const name of [
  "reviewDeadlineMs",
  "callTimeoutMs",
  "readTimeoutMs",
  "clientAllowanceMs",
]) {
  if (
    !appTiming ||
    !Object.hasOwn(appTiming, name) ||
    !Number.isSafeInteger(appTiming[name]) ||
    appTiming[name] <= 0
  )
    throw new Error(`Invalid MCP App call timing: ${name}`)
  mcpAppCallTiming[name] = appTiming[name]
}
if (Object.keys(appTiming).length !== Object.keys(mcpAppCallTiming).length)
  throw new Error("MCP App call timing has unknown fields")
mcpAppCallTiming.callDeadlineMs =
  mcpAppCallTiming.reviewDeadlineMs +
  mcpAppCallTiming.callTimeoutMs +
  mcpAppCallTiming.clientAllowanceMs
if (mcpAppCallTiming.callDeadlineMs > 2_147_483_647)
  throw new Error("MCP App call deadline exceeds the runtime timer range")
// A read is waited on for a call's deadline (the description below); a read
// longer than a call would be abandoned while the gateway still answers it.
if (mcpAppCallTiming.readTimeoutMs > mcpAppCallTiming.callTimeoutMs)
  throw new Error("MCP App read timeout outlasts a call")

const recheckBudget = schema["x-recheckBudget"]
if (
  !recheckBudget ||
  Object.keys(recheckBudget).sort().join() !== "perWindow,remembered,windowMs" ||
  !Number.isSafeInteger(recheckBudget.remembered) ||
  recheckBudget.remembered < recheckBudget.perWindow ||
  !Number.isSafeInteger(recheckBudget.perWindow) ||
  recheckBudget.perWindow <= 0 ||
  !Number.isSafeInteger(recheckBudget.windowMs) ||
  recheckBudget.windowMs <= 0 ||
  schema.$defs.AgentRuntimeRateLimitedDetails.properties.retryAfterMs.maximum !==
    recheckBudget.windowMs
)
  throw new Error(
    "x-recheckBudget must be positive, remember at least a window, and bound retryAfterMs",
  )
const inspectPolicy = schema["x-mcpServerInspect"]
const mcpServerInspect = {}
for (const name of [
  "deadlineMs",
  "maxToolPages",
  "maxUiReads",
  "maxConcurrent",
  "clientAllowanceMs",
]) {
  if (
    !inspectPolicy ||
    !Object.hasOwn(inspectPolicy, name) ||
    !Number.isSafeInteger(inspectPolicy[name]) ||
    inspectPolicy[name] <= 0
  )
    throw new Error(`Invalid MCP server inspection policy: ${name}`)
  mcpServerInspect[name] = inspectPolicy[name]
}
if (Object.keys(inspectPolicy).length !== Object.keys(mcpServerInspect).length)
  throw new Error("MCP server inspection policy has unknown fields")
mcpServerInspect.requestDeadlineMs =
  mcpServerInspect.deadlineMs + mcpServerInspect.clientAllowanceMs
if (mcpServerInspect.requestDeadlineMs > 2_147_483_647)
  throw new Error("MCP server inspection deadline exceeds the runtime timer range")

const timeLimits = {
  common: commonLimits,
  owned: ownedTimeLimits(
    { passiveReadTiming, mcpAppCallTiming, mcpServerInspect },
    JSON.parse(
      readFileSync(resolve(root, "protocol/defaults/agent-startup-budgets.json"), "utf8"),
    ),
  ),
}
const facts = methodFacts({
  timeLimits,
  facts: factTable.methods,
  errorGroups: factTable.errorGroups,
  sharedErrors,
  methods: productMethods,
  errorEnums,
  defs: schema.$defs,
  hints: surfaceHints,
})

// The rules for a stored MCP server, owned by the SDK (StdioMcpServer::problem,
// problem_in and McpServerLaunch::problem) and published as schema data so the
// schema's prose and a client name the same numbers: each value must equal the
// SDK constant it names, or generation fails.
const mcpServerRules = {}
{
  const rules = schema["x-mcpServerRules"]
  const owners = {
    maxServers: [
      "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVERS",
    ],
    nameMaxBytes: [
      "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_NAME_BYTES",
    ],
    maxArgs: [
      "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_ARGS",
    ],
    argMaxBytes: [
      "nessa-agent-ports/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_ARG_BYTES",
    ],
    environmentNameMaxBytes: [
      "nessa-agent-ports/src/agent_execution/mcp_servers/launch.rs",
      "MAX_MCP_ENVIRONMENT_NAME_BYTES",
    ],
  }
  if (!rules || Object.keys(rules).length !== Object.keys(owners).length)
    throw new Error("MCP server rules must name exactly the SDK's bounds")
  for (const [name, [file, constant]] of Object.entries(owners)) {
    const source = readFileSync(resolve(root, `crates/${file}`), "utf8")
    const owned = Number(
      source
        .match(new RegExp(`pub const ${constant}: usize = ([0-9_]+);`))?.[1]
        .replaceAll("_", ""),
    )
    if (
      !Object.hasOwn(rules, name) ||
      !Number.isSafeInteger(owned) ||
      rules[name] !== owned
    )
      throw new Error(`x-mcpServerRules.${name} drifted from the SDK's ${constant}`)
    mcpServerRules[name] = owned
  }
}

// A channel's bounds, owned by the gateway's channel value objects and
// published as schema data so its prose and a client name the same numbers:
// each value must equal the constant it names, or generation fails.
const channelRules = {}
{
  const rules = schema["x-channelRules"]
  const owners = {
    maxChannels: "MAX_CHANNELS_PER_OWNER",
    maxNameChars: "MAX_CHANNEL_NAME_CHARS",
    maxNotesBytes: "MAX_CHANNEL_NOTES_BYTES",
    maxResources: "MAX_CHANNEL_RESOURCES",
    maxResourceBytes: "MAX_CHANNEL_RESOURCE_BYTES",
    maxPathBytes: "MAX_CHANNEL_PATH_BYTES",
    maxTwins: "MAX_CHANNEL_TWINS",
    maxTwinGatewayBytes: "MAX_TWIN_GATEWAY_BYTES",
    maxCopyBytes: "MAX_COPY_BYTES",
    copyChunkBytes: "COPY_CHUNK_BYTES",
  }
  if (!rules || Object.keys(rules).length !== Object.keys(owners).length)
    throw new Error("Channel rules must name exactly the gateway's bounds")
  const source = readFileSync(
    resolve(root, "crates/nessa-conversation/src/domain/value_objects/channel.rs"),
    "utf8",
  )
  for (const [name, constant] of Object.entries(owners)) {
    const owned = Number(
      source
        .match(new RegExp(`pub const ${constant}: usize = ([0-9_]+);`))?.[1]
        .replaceAll("_", ""),
    )
    if (
      !Object.hasOwn(rules, name) ||
      !Number.isSafeInteger(owned) ||
      rules[name] !== owned
    )
      throw new Error(`x-channelRules.${name} drifted from the gateway's ${constant}`)
    channelRules[name] = owned
  }
}

const nessaRelay = schema["x-nessaRelay"]
{
  const source = readFileSync(resolve(root, "crates/nessa-protocol/src/relay.rs"), "utf8")
  const owned = source.match(/pub const DEFAULT_NATIVE_RELAY: &str = "([^"]+)";/)?.[1]
  if (typeof nessaRelay !== "string" || owned === undefined || nessaRelay !== owned)
    throw new Error("x-nessaRelay drifted from the protocol's DEFAULT_NATIVE_RELAY")
}

// The domain admits finite lifetimes. Schema/client bounds are its publication,
// checked before any generated artifact is written.
{
  const source = readFileSync(
    resolve(root, "crates/nessa-conversation/src/domain/value_objects/vm_lifetime.rs"),
    "utf8",
  )
  for (const [field, constant] of [
    ["minimum", "MIN_SECONDS"],
    ["maximum", "MAX_SECONDS"],
  ]) {
    const literal = source.match(new RegExp(`const ${constant}: u64 = ([0-9_]+);`))?.[1]
    const owned = Number(literal?.replaceAll("_", ""))
    if (!Number.isSafeInteger(owned) || schema.$defs.VmLifetimeSeconds?.[field] !== owned)
      throw new Error(`VmLifetimeSeconds.${field} drifted from the domain's ${constant}`)
  }
}

const sdkFrames = readFileSync(
  resolve(root, "crates/nessa-session-records/src/stream_fact.rs"),
  "utf8",
)
const sdkSource = readFileSync(
  resolve(root, "crates/nessa-session-records/src/physical_record.rs"),
  "utf8",
)
const maxOrdinaryResponseBytes = schema["x-frameBytes"]?.maxPayloadBytes
if (!Number.isSafeInteger(maxOrdinaryResponseBytes))
  throw new Error("x-frameBytes.maxPayloadBytes is the request frame maximum")
const pieceKiB = Number(sdkFrames.match(/MAX_PIECE_BYTES: usize = (\d+) \* 1024;/)?.[1])
const pieceHeader = Number(sdkFrames.match(/PIECE_HEADER_BYTES: usize = (\d+);/)?.[1])
if (
  !pieceKiB ||
  !pieceHeader ||
  !maxOrdinaryResponseBytes ||
  !sdkSource.includes(
    "1 + stream_fact::PIECE_HEADER_BYTES + stream_fact::MAX_PIECE_BYTES;",
  )
)
  throw new Error("SDK physical record maximum needs an explicit generator update")
const maxPhysicalRecordPayloadBytes = 1 + pieceHeader + pieceKiB * 1024
const pageRequest = schema.$defs.RecordPageRequest.properties
for (const field of ["maxPayloadBytes", "maxRecordBytes"]) {
  if (pageRequest[field].maximum !== maxPhysicalRecordPayloadBytes)
    throw new Error(`${field} drifted from the SDK physical maximum`)
}
const snake = (name) => name.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)
validateRefusedNulls(schema.$defs)
function optionalRust(node) {
  const rust = type(node, true)
  return `Option<${node["x-keeps-null"] ? rust : rust.replace(/^Option<(.*)>$/, "$1")}>`
}
function type(node, rust) {
  // A pairing byte array is the owner's fixed width, so serde refuses any other length.
  if (Object.hasOwn(node, "x-pairing-byte-array"))
    return rust ? `[u8; ${node.minItems}]` : "number[]"
  if (node.tsType === "unknown") return rust ? "serde_json::Value" : "unknown"
  if (node.$ref) {
    const name = node.$ref.split("/").at(-1)
    return name
  }
  if (node.enum && !rust) return node.enum.map(JSON.stringify).join(" | ")
  const nullable = nullableReference(node)
  if (nullable)
    return rust ? `Option<${type(nullable, true)}>` : `${type(nullable, false)} | null`
  if (Array.isArray(node.type) && rust)
    return `Option<${type({ ...node, type: node.type.find((value) => value !== "null") }, true)}>`
  if (Array.isArray(node.type) && !rust)
    return node.type
      .map((value) => (value === "null" ? "null" : type({ ...node, type: value }, false)))
      .join(" | ")
  if (node.const !== undefined && !rust) return JSON.stringify(node.const)
  if (node.type === "string") return rust ? "String" : "string"
  // Signed only where the schema admits a negative value, such as a
  // JSON-RPC error code.
  if (node.type === "integer") return rust ? (node.minimum < 0 ? "i64" : "u64") : "number"
  if (node.type === "boolean") return rust ? "bool" : "boolean"
  if (node.type === "array")
    return rust ? `Vec<${type(node.items, true)}>` : `${type(node.items, false)}[]`
  throw new Error(`Unsupported schema node: ${JSON.stringify(node)}`)
}
const rustKeywords = new Set([
  "box",
  "type",
  "match",
  "move",
  "ref",
  "self",
  "use",
  "where",
])
function rustField(field) {
  const name = snake(field)
  return rustKeywords.has(name) ? `r#${name}` : name
}
function nullableReference(node) {
  if (!Array.isArray(node.anyOf)) return undefined
  const [first, second, ...rest] = node.anyOf
  if (
    rest.length > 0 ||
    second?.type !== "null" ||
    Object.keys(second).length !== 1 ||
    !first?.$ref
  )
    throw new Error(`Unsupported anyOf: ${JSON.stringify(node)}`)
  return first
}
// Keep schema documentation in generated declarations so TypeDoc can render it.
function doc(description) {
  return description ? `/** ${description.replaceAll("*/", "* /")} */\n` : ""
}
let ts =
  "/* eslint-disable */\n/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */\n"
const areaTable = JSON.parse(
  readFileSync(resolve(root, "protocol/product/areas.json"), "utf8"),
)
const rustPieces = rustContract({
  defs: schema.$defs,
  areas: shapeAreas({
    defs: schema.$defs,
    methods: productMethods,
    events: manifest.events,
    names,
    errorEnums,
    errorDetails,
    declared: placedByHand(areaTable.shapes, "shape"),
  }),
  limits: placedByHand(areaTable.limits, "limit"),
  events: eventAreas({
    events: manifest.events,
    names,
    declared: placedByHand(areaTable.events, "event"),
  }),
  errorEnums,
})
for (const [name, def] of Object.entries(schema.$defs)) {
  ts += doc(def.description)
  if (def.enum) {
    const pascal = (value) =>
      value
        .split(/[_.-]/)
        .map((p) => p[0].toUpperCase() + p.slice(1))
        .join("")
    ts += `export const ${name} = ${JSON.stringify(Object.fromEntries(def.enum.map((v) => [pascal(v), v])))} as const\nexport type ${name} = typeof ${name}[keyof typeof ${name}]\n`
    let rust = `#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]\npub enum ${name} {${def.enum.map((value) => `#[serde(rename = ${JSON.stringify(value)})] ${pascal(value)}`).join(",")}}\n`
    rust += `impl ${name} { pub fn as_str(self) -> &'static str { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${JSON.stringify(v)}`).join(",")} } } }\n`
    if (def["x-close-policy"]) {
      ts += `export const sessionClosePolicy = ${JSON.stringify(def["x-close-policy"])} as const\n`
      rust += `impl ${name} { pub fn web_socket_code(self) -> u16 { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${def["x-close-policy"][v].webSocketCode}`).join(",")} } } pub fn retryable(self) -> bool { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${def["x-close-policy"][v].retryable}`).join(",")} } } }\n`
    }
    rustPieces.shape(name, rust)
    continue
  }
  // A reusable integer definition keeps request and response bounds under
  // one schema owner, like named string definitions below.
  if (def.type === "integer" && !def.properties) {
    ts += `export type ${name} = ${type(def, false)}\n`
    rustPieces.shape(name, `pub type ${name} = ${type(def, true)};\n`)
    continue
  }
  if (def.type === "string" && !def.properties) {
    ts += `export type ${name} = string\n`
    rustPieces.shape(name, `pub type ${name} = String;\n`)
    continue
  }
  ts += `export interface ${name} {\n`
  let rust = `#[derive(${detailShapes.has(name) ? "Debug, Clone, PartialEq, Eq, " : ""}Deserialize, Serialize)]\n#[serde(rename_all = "camelCase", deny_unknown_fields)]\npub struct ${name} {\n`
  for (const [field, node] of Object.entries(def.properties)) {
    const optional = !def.required.includes(field)
    ts += doc(node.description)
    ts += `  ${field}${optional ? "?" : ""}: ${type(node, false)}\n`
    rust += `${optional ? `#[serde(default, ${node["x-refuses-null"] || node["x-keeps-null"] ? 'deserialize_with = "PRESENT", ' : ""}skip_serializing_if = "Option::is_none")]\n` : Array.isArray(node.type) || nullableReference(node) ? '#[serde(deserialize_with = "Option::deserialize")]\n' : ""}pub ${rustField(field)}: ${optional ? optionalRust(node) : type(node, true)},\n`
  }
  ts += "}\n"
  rustPieces.shape(name, `${rust}}\n`)
}
// Lifetime request/response validation consumes the same published integer
// definition; clients do not retype the provider's representation bounds.
ts += `export const vmLifetimeSeconds = ${JSON.stringify({ minimum: schema.$defs.VmLifetimeSeconds.minimum, maximum: schema.$defs.VmLifetimeSeconds.maximum })} as const\n`

/**
 * The one value every array of `field` referring to `kind` agrees on, so a
 * bound that drifted between two commands is a generation failure rather than a
 * constant the client quietly copies from whichever array was read first.
 *
 * A message names two kinds of attachment and they are separate arrays, because
 * they are carried in opposite ways: an image's bytes travel with the message
 * and a linked file's never do. Each array therefore has its own bounds, and
 * each is checked across every command that spells one.
 */
function arrayBound(field, kind, keyword) {
  const arrays = Object.entries(schema.$defs).flatMap(([name, def]) =>
    Object.entries(def.properties ?? {})
      .filter(
        ([property, node]) =>
          property === field && node.items?.$ref?.endsWith(`/${kind}`),
      )
      .map(([, node]) => [name, node[keyword]]),
  )
  if (arrays.length === 0) throw new Error(`No ${field} array carries ${keyword}`)
  const [[, bound]] = arrays
  const disagreeing = arrays.filter(([, value]) => value !== bound)
  if (bound === undefined || disagreeing.length > 0)
    throw new Error(`${field} arrays disagree on ${keyword}: ${JSON.stringify(arrays)}`)
  return bound
}
/** One value the schema states in several places, refused unless they agree. */
function agreeing(name, values) {
  const [first] = values
  if (first === undefined || values.some((value) => value !== first))
    throw new Error(`${name} disagree: ${JSON.stringify(values)}`)
  return first
}
// The most peer gateways one gateway keeps: the list's bound is the store's,
// so the server refuses one more rather than list fewer than it holds.
const maxPeers = schema.$defs.PeerGatewaysListResult.properties.items.maxItems
if (!Number.isSafeInteger(maxPeers) || maxPeers <= 0)
  throw new Error("Invalid peer list bound")
rustPieces.limit(`pub const MAX_PEERS: usize = ${maxPeers};\n`)
const maxIssueCountsProjects = schema.$defs.IssueCounts.properties.projects.maxItems
const maxChannels = schema["x-channelRules"]?.maxChannels
if (
  !Number.isSafeInteger(maxIssueCountsProjects) ||
  !Number.isSafeInteger(maxChannels) ||
  maxIssueCountsProjects < maxChannels + 1
)
  throw new Error("Invalid issue counts bound")
rustPieces.limit(
  `pub const MAX_ISSUE_COUNTS_PROJECTS: usize = ${maxIssueCountsProjects};\n`,
)
ts += `export const maxIssueCountsProjects = ${maxIssueCountsProjects} as const\n`
ts += `export const nessaRelay = ${JSON.stringify(nessaRelay)} as const\n`
const followLimits = schema["x-followLimits"]
for (const name of ["follows", "readsAtOnce", "askAgainMs", "writeMs"])
  if (!Number.isSafeInteger(followLimits?.[name]) || followLimits[name] <= 0)
    throw new Error(`Invalid follow limit: ${name}`)
if (Object.keys(followLimits).length !== 4) throw new Error("Unknown follow limit")
ts += `export const maxConnectionFollows = ${followLimits.follows} as const\n`
rustPieces.limit(`pub const MAX_CONNECTION_FOLLOWS: usize = ${followLimits.follows};\n`)
rustPieces.limit(
  `pub const MAX_CONNECTION_FOLLOW_READS: usize = ${followLimits.readsAtOnce};\n`,
)
rustPieces.limit(`pub const FOLLOW_ASK_AGAIN_MS: u64 = ${followLimits.askAgainMs};\n`)
rustPieces.limit(`pub const FOLLOW_WRITE_MS: u64 = ${followLimits.writeMs};\n`)
const { feedsOfOne, closeCode, took, ...otherLiveFeed } = schema["x-liveFeed"] ?? {}
if (
  !Number.isSafeInteger(feedsOfOne) ||
  feedsOfOne <= 0 ||
  !Number.isSafeInteger(closeCode) ||
  closeCode < 4000 ||
  closeCode > 4999 ||
  !/^[a-z]+$/.test(took) ||
  Object.keys(otherLiveFeed).length > 0
)
  throw new Error("Invalid x-liveFeed")
ts += `export const liveFeedWire = ${JSON.stringify({ feedsOfOne, closeCode, took })} as const\n`
rustPieces.limit(`pub const MAX_LIVE_FEEDS_OF_ONE: usize = ${feedsOfOne};\n`)
rustPieces.limit(`pub const LIVE_FEED_CLOSE_CODE: u16 = ${closeCode};\n`)
rustPieces.limit(`pub const LIVE_FEED_TOOK: &str = ${JSON.stringify(took)};\n`)
const { controls: connectionControls, ...otherConnectionCalls } =
  schema["x-connectionCalls"] ?? {}
if (!Number.isSafeInteger(connectionControls) || connectionControls <= 0)
  throw new Error("Invalid x-connectionCalls.controls")
if (Object.keys(otherConnectionCalls).length > 0)
  throw new Error("Unknown x-connectionCalls limit")
rustPieces.limit(`pub const MAX_CONNECTION_CONTROLS: usize = ${connectionControls};\n`)
const backgroundId = schema.$defs.SessionTool.properties.backgroundTaskId
rustPieces.limit(
  `pub const BACKGROUND_TASK_ID_PATTERN: &str = ${JSON.stringify(backgroundId.pattern)};\n`,
)
rustPieces.limit(
  `pub const MIN_BACKGROUND_TASK_ID_CHARACTERS: usize = ${backgroundId.minLength};\n`,
)
rustPieces.limit(
  `pub const MAX_BACKGROUND_TASK_ID_CHARACTERS: usize = ${backgroundId.maxLength};\n`,
)
const incarnation = schema.$defs.SessionViewCursor.properties.incarnation
if (
  !Number.isSafeInteger(incarnation.minLength) ||
  !Number.isSafeInteger(incarnation.maxLength) ||
  incarnation.minLength < 1 ||
  incarnation.maxLength < incarnation.minLength
)
  throw new Error("Invalid view cursor publication")
ts += `export const maxViewCursorIncarnationLength = ${incarnation.maxLength} as const\n`
rustPieces.limit(
  `pub const MIN_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = ${incarnation.minLength};\n`,
)
rustPieces.limit(
  `pub const MAX_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = ${incarnation.maxLength};\n`,
)
const library = schema.$defs.ArtifactsListParams.properties
const libraryResult = schema.$defs.ArtifactsListResult
if (
  !Number.isSafeInteger(library.limit.maximum) ||
  !Number.isSafeInteger(library.limit["x-default"]) ||
  library.limit["x-default"] < library.limit.minimum ||
  library.limit["x-default"] > library.limit.maximum ||
  libraryResult.properties.items.maxItems !== library.limit.maximum ||
  !Number.isSafeInteger(library.query.maxLength) ||
  !Number.isSafeInteger(libraryResult["x-pageBytes"])
)
  throw new Error("Invalid Library page publication")
rustPieces.limit(`pub const MAX_LIBRARY_PAGE: usize = ${library.limit.maximum};\n`)
rustPieces.limit(
  `pub const DEFAULT_LIBRARY_PAGE: usize = ${library.limit["x-default"]};\n`,
)
rustPieces.limit(
  `pub const MAX_LIBRARY_QUERY_CHARS: usize = ${library.query.maxLength};\n`,
)
rustPieces.limit(
  `pub const LIBRARY_PAGE_BYTES: usize = ${libraryResult["x-pageBytes"]};\n`,
)
ts += `export const maxLibraryPage = ${library.limit.maximum} as const\n`
ts += `export const maxLibraryQueryCharacters = ${library.query.maxLength} as const\n`
const simulatorLimits = {
  dragMs: schema.$defs.SimulatorDragParams.properties.milliseconds.maximum,
  textBytes: schema.$defs.SimulatorTypeParams.properties.text["x-utf8MaxBytes"],
  keys: schema["x-simulatorLimits"]?.keysAtOnce,
}
for (const [name, limit] of Object.entries(simulatorLimits))
  if (!Number.isSafeInteger(limit) || limit <= 0)
    throw new Error(`Invalid simulator limit: ${name}`)
if (
  !schema.$defs.SimulatorTypeParams.properties.byKeys.description.includes(
    `at most ${simulatorLimits.keys} letters`,
  )
)
  throw new Error("SimulatorTypeParams.byKeys must say the most letters")
rustPieces.limit(`pub const MAX_SIMULATOR_DRAG_MS: u64 = ${simulatorLimits.dragMs};\n`)
rustPieces.limit(`pub const MAX_SIMULATOR_KEYS: usize = ${simulatorLimits.keys};\n`)
rustPieces.limit(
  `pub const MAX_SIMULATOR_TEXT_BYTES: usize = ${simulatorLimits.textBytes};\n`,
)
ts += `export const simulatorLimits = ${JSON.stringify(simulatorLimits)} as const\n`
const transcriptStates = schema.$defs.SessionView.properties.transcriptState.enum
if (
  !Array.isArray(transcriptStates) ||
  transcriptStates.length === 0 ||
  transcriptStates.some((state) => typeof state !== "string" || state.length === 0) ||
  new Set(transcriptStates).size !== transcriptStates.length
)
  throw new Error("Invalid transcript state publication")
ts += `export const transcriptStates = ${JSON.stringify(transcriptStates)} as const\n`
rustPieces.limit(
  `pub const TRANSCRIPT_STATES: &[&str] = &[${transcriptStates.map((state) => JSON.stringify(state)).join(", ")}];\n`,
)
const image = schema.$defs.ImageAttachment.properties
const mcpCall = schema.$defs.McpAppsCallToolParams.properties
const mcpRead = schema.$defs.McpAppsGetResourceParams.properties
const mcpResource = schema.$defs.McpAppsGetResourceResult.properties
const mcpMessage = schema.$defs.McpAppsSendMessageParams.properties
const mcpContext = schema.$defs.McpAppsSetModelContextParams.properties
const messageApp = schema.$defs.SessionMessageMcpApp.properties
const linked = schema.$defs.LinkedFile.properties
// Named for what a reader of the client says, not for the schema's field paths.
const catalogueDecimalFields = [
  schema.$defs.CatalogueEntryKey.properties.creation,
  schema.$defs.CatalogueDescriptor.properties.revision,
  schema.$defs.CataloguePass.properties.completed,
  schema.$defs.CataloguePass.properties.boundary,
  schema.$defs.CataloguePass.properties.generation,
  schema.$defs.SessionsGetCatalogHeadResult.properties.head,
  schema.$defs.SessionObserveCursor.properties.boundary,
  schema.$defs.SessionObserveCursor.properties.creation,
]
const toolPolicy = schema.$defs.SessionToolPolicy.properties
const sharePage = agreeing("grants.list page size", [
  schema.$defs.GrantsListParams.properties.limit.maximum,
  schema.$defs.GrantsListResult.properties.items.maxItems,
])
if (!Number.isSafeInteger(schema.$defs.GrantsListResult["x-maxGrants"]))
  throw new Error("GrantsListResult must publish x-maxGrants")
// What one review may hold, and how many may be open, are the SDK's: it
// refuses a live review past them when it arrives. The schema publishes the
// same numbers, so a view never has to leave a waiting review out.
const reviewLimits = readFileSync(
  resolve(
    root,
    "crates/nessa-agent-domain/src/agent_execution/permissions/value_objects/review_limits.rs",
  ),
  "utf8",
)
const reviewLimit = (constant) => {
  const owned = Number(
    reviewLimits
      .match(new RegExp(`pub const ${constant}: usize = ([0-9_]+);`))?.[1]
      .replaceAll("_", ""),
  )
  if (!Number.isSafeInteger(owned)) throw new Error(`SDK ${constant} is not readable`)
  return owned
}
const permission = schema.$defs.SessionPermission.properties
// A view lists every review the agent holds open and every app review beside
// them; the gateway holds the second number and asserts the sum where it
// lists them (`MAX_LISTED_REVIEWS`).
if (
  !(
    schema.$defs.SessionView.properties.permissions.maxItems >
    reviewLimit("MAX_OPEN_REVIEWS")
  )
)
  throw new Error("The product schema lists fewer reviews than the SDK holds open")
// A view lists every question the agent holds open, each by a small entry
// the projection keeps room for (`MAX_QUESTION_LIST_BYTES`).
const questionLimits = readFileSync(
  resolve(
    root,
    "crates/nessa-agent-domain/src/agent_execution/questions/value_objects/question.rs",
  ),
  "utf8",
)
const maxOpenQuestions = Number(
  questionLimits
    .match(/pub const MAX_OPEN_QUESTIONS: usize = ([0-9_]+);/)?.[1]
    .replaceAll("_", ""),
)
if (schema.$defs.SessionView.properties.questions.maxItems !== maxOpenQuestions)
  throw new Error(
    "The product schema's question list drifted from the SDK's MAX_OPEN_QUESTIONS",
  )
for (const [published, constant] of [
  [permission.options.maxItems, "MAX_REVIEW_OPTIONS"],
  [
    schema.$defs.SessionPermissionOption.properties.label["x-utf8MaxBytes"],
    "MAX_REVIEW_OPTION_LABEL_BYTES",
  ],
  [permission.toolName["x-utf8MaxBytes"], "MAX_REVIEW_TOOL_NAME_BYTES"],
]) {
  if (published !== reviewLimit(constant))
    throw new Error(
      `The product schema's review bound drifted from the SDK's ${constant}`,
    )
}
const tabSource = readFileSync(
  resolve(root, "crates/nessa-gateway/src/product/app_tabs.rs"),
  "utf8",
)
const tabParams = schema.$defs.WindowOpenTabParams.properties
for (const [published, constant] of [
  [tabParams.url["x-utf8MaxBytes"], "MAX_TAB_URL_BYTES"],
  [tabParams.at["x-utf8MaxBytes"], "MAX_TAB_AT_BYTES"],
  [tabParams.title.maxLength, "MAX_TAB_TITLE_CHARS"],
]) {
  const owned = tabSource
    .match(new RegExp(`pub const ${constant}: usize = ([0-9_]+);`))?.[1]
    .replaceAll("_", "")
  if (published !== Number(owned))
    throw new Error(`The product schema's tab bound drifted from ${constant}`)
}
const tabKindsAnswered = [
  ...(tabSource.match(/const KINDS: [^=]+= \[([^\]]*)\]/)?.[1] ?? "").matchAll(
    /TabKind::(\w+)/g,
  ),
].map(([, kind]) => kind[0].toLowerCase() + kind.slice(1))
if (tabKindsAnswered.join() !== schema.$defs.TabKind.enum.join())
  throw new Error("The tab kinds a yes can name drifted from the schema's TabKind")
// A plan's length has one owner: the SDK's `PlanProgress::MAX_STEPS`. The
// schema publishes it on each count, and the client reads it from `bounds`.
const planSteps = (() => {
  const owned = Number(
    readFileSync(
      resolve(root, "crates/nessa-agent-ports/src/agent_execution/executions/events.rs"),
      "utf8",
    )
      .match(/pub const MAX_STEPS: u16 = ([0-9_]+);/)?.[1]
      .replaceAll("_", ""),
  )
  if (!Number.isSafeInteger(owned))
    throw new Error("SDK PlanProgress::MAX_STEPS is not readable")
  const plan = schema.$defs.SessionPlanProgress.properties
  for (const count of ["completed", "inProgress", "total"])
    if (plan[count].maximum !== owned)
      throw new Error(
        `The product schema's plan ${count} bound drifted from the SDK's PlanProgress::MAX_STEPS`,
      )
  return owned
})()
const ownedConstant = (path, name, type) => {
  const owned = Number(
    readFileSync(resolve(root, path), "utf8")
      .match(new RegExp(`pub const ${name}: ${type} = ([0-9_]+);`))?.[1]
      ?.replaceAll("_", ""),
  )
  if (!Number.isSafeInteger(owned)) throw new Error(`${path} ${name} is not readable`)
  return owned
}
const artifactVersions = (() => {
  const owned = ownedConstant(
    "crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/artifact_ask.rs",
    "MAX_VERSIONS",
    "u32",
  )
  if (
    schema.$defs.ArtifactVersion.maximum !== owned ||
    schema.$defs.ArtifactsListVersionsResult.properties.items.maxItems !== owned
  )
    throw new Error(
      "The product schema's artifact version bound drifted from the SDK's ArtifactId::MAX_VERSIONS",
    )
  return owned
})()
{
  const quote = ownedConstant(
    "crates/nessa-agent-domain/src/agent_execution/prompts/value_objects/artifact_ask.rs",
    "MAX_QUOTE_BYTES",
    "usize",
  )
  const d = schema.$defs
  if (
    d.SessionArtifactReference.properties.quote.maxLength !== quote ||
    d.SessionArtifactReference.properties.quote["x-utf8MaxBytes"] !== quote ||
    ownedConstant(
      "crates/nessa-artifacts/src/domain/comments.rs",
      "MAX_QUOTE_BYTES",
      "usize",
    ) !== quote
  )
    throw new Error(
      "An asked quote's bound drifted from the SDK's ArtifactAsk::MAX_QUOTE_BYTES or the comment anchor's",
    )
}
{
  const comments = "crates/nessa-artifacts/src/domain/comments.rs"
  const replies = ownedConstant(comments, "MAX_REPLIES", "usize")
  if (
    schema.$defs.ArtifactsListCommentsResult.properties.items.maxItems !==
      ownedConstant(comments, "PAGE_THREADS", "usize") ||
    schema.$defs.ArtifactComment.properties.replies.maxItems !== replies ||
    schema.$defs.ArtifactComment.properties.replyCount.maximum !== replies ||
    schema.$defs.ArtifactsListRepliesResult.properties.items.maxItems !== replies
  )
    throw new Error(
      "The product schema's comment bounds drifted from nessa-artifacts' ArtifactCommentLimits",
    )
}
// An app package past one frame travels as a transfer: the most bytes one
// holds, and the most one part carries. The gateway's transfer store and the
// client's sender and reader both read these.
const appTransfer = (() => {
  const d = schema.$defs
  const maxBytes = agreeing("app transfer bytes", [
    d.PluginTransfer.properties.size.maximum,
    d.PluginsBeginTransferParams.properties.size.maximum,
    d.PluginsWriteTransferParams.properties.offset.maximum,
    d.PluginsWriteTransferResult.properties.received.maximum,
    d.PluginsReadTransferParams.properties.offset.maximum,
    d.PluginsReadTransferResult.properties.offset.maximum,
  ])
  const partBytes = d.PluginsReadTransferParams.properties.maxBytes.maximum
  agreeing("app transfer part base64", [
    Math.ceil(partBytes / 3) * 4,
    d.PluginsWriteTransferParams.properties.data.maxLength,
    d.PluginsReadTransferResult.properties.data.maxLength,
  ])
  if (!Number.isSafeInteger(maxBytes) || !Number.isSafeInteger(partBytes))
    throw new Error("Invalid app transfer bounds")
  return { maxBytes, partBytes }
})()
rustPieces.limit(`pub const MAX_APP_TRANSFER_BYTES: u64 = ${appTransfer.maxBytes};\n`)
rustPieces.limit(
  `pub const MAX_APP_TRANSFER_PART_BYTES: usize = ${appTransfer.partBytes};\n`,
)
const appRequestIdBytes = (asked) =>
  agreeing(
    "app request id bytes",
    asked.map(({ properties }) => properties.requestId["x-utf8MaxBytes"]),
  )
const appRequests = {
  changes: appRequestIdBytes([
    schema.$defs.PluginsRevokeTrustParams,
    schema.$defs.PluginsInstallParams,
    schema.$defs.PluginsSetPinnedParams,
    schema.$defs.PluginsSetPermissionParams,
    schema.$defs.PluginsUpdateParams,
    schema.$defs.PluginsSetVersionApprovedParams,
    schema.$defs.PluginsSetSourceBlockedParams,
    schema.$defs.PluginsUninstallParams,
  ]),
  credentials: appRequestIdBytes([
    schema.$defs.PluginsIssueCredentialParams,
    schema.$defs.PluginsRevokeCredentialsParams,
    schema.$defs.PluginsStopSessionsParams,
  ]),
}
rustPieces.limit(`pub const MAX_APP_REQUEST_ID_BYTES: usize = ${appRequests.changes};\n`)
rustPieces.limit(
  `pub const MAX_APP_CREDENTIAL_REQUEST_ID_BYTES: usize = ${appRequests.credentials};\n`,
)
// The gateway refuses a principal id over this many UTF-8 bytes; a caller that
// builds one (an outside app's key) clips to it.
const maxPrincipalIdBytes = schema.$defs.ProductPrincipal.properties.id["x-utf8MaxBytes"]
if (!Number.isSafeInteger(maxPrincipalIdBytes) || maxPrincipalIdBytes <= 0)
  throw new Error("Invalid principal id bound")
rustPieces.limit(`pub const MAX_PRINCIPAL_ID_BYTES: usize = ${maxPrincipalIdBytes};\n`)
const bounds = {
  maxOrdinaryResponseBytes,
  maxPrincipalIdBytes,
  maxAppTransferBytes: appTransfer.maxBytes,
  maxAppTransferPartBytes: appTransfer.partBytes,
  maxPlanSteps: planSteps,
  maxArtifactVersions: artifactVersions,
  // The same gateway limit, read where it bites a client: the gateway takes no
  // WebSocket message longer (`max_message_size`), and its read loop closes the
  // socket on one rather than answering it, so a client must not send one.
  maxRequestFrameBytes: maxOrdinaryResponseBytes,
  maxReadyMethods: schema.$defs.ConnectionReady.properties.methods.maxItems,
  maxAuthCredentialCharacters:
    schema.$defs.ConnectionAuthenticateParams.properties.credential.maxLength,
  maxProductClientIdCharacters:
    schema.$defs.ProductClientMetadata.properties.id.maxLength,
  maxProductSurfaceInstanceCharacters:
    schema.$defs.ProductSurface.properties.instance.maxLength,
  maxPhysicalRecordPayloadBytes,
  maxRecordPageRecords: pageRequest.maxRecords.maximum,
  maxRecordPagePayloadBytes: pageRequest.maxPayloadBytes.maximum,
  maxRecordResponseBytes: schema.$defs.SessionsListRecordsResult["x-maxEncodedBytes"],
  maxRuntimeRequestIdBytes: agreeing("runtime command request id bytes", [
    schema.$defs.AgentsCheckRuntimesParams.properties.requestId["x-utf8MaxBytes"],
    schema.$defs.AgentsSetExecutablePathParams.properties.requestId["x-utf8MaxBytes"],
  ]),
  maxCloudRequestIdBytes: agreeing(
    "cloud request id bytes",
    Object.entries(manifest.methods)
      .filter(([method]) => names.methods[method]?.area === "cloud")
      .map(([, { params }]) => schema.$defs[params]?.properties.requestId)
      .filter((requestId) => requestId !== undefined)
      .map((requestId) => requestId["x-utf8MaxBytes"]),
  ),
  maxExecutablePathBytes: agreeing("agent executable path bytes", [
    schema.$defs.AgentsSetExecutablePathParams.properties.path["x-utf8MaxBytes"],
    schema.$defs.AgentRuntimeStatus.properties.path["x-utf8MaxBytes"],
    schema.$defs.AgentRuntimeStatus.properties.newerPath["x-utf8MaxBytes"],
  ]),
  minNativeHooksRequestIdCharacters:
    schema.$defs.AgentsSetNativeHooksParams.properties.requestId.minLength,
  maxNativeHooksRequestIdBytes: agreeing("native hooks request id bytes", [
    schema.$defs.AgentsSetNativeHooksParams.properties.requestId["x-utf8MaxBytes"],
    schema.$defs.AgentsSetNativeHooksResult.properties.requestId["x-utf8MaxBytes"],
  ]),
  minLaunchSourceRequestIdCharacters: agreeing("launch source request id length", [
    schema.$defs.AgentsSetLaunchSourceParams.properties.requestId.minLength,
    schema.$defs.AgentsApplyLaunchSourcesParams.properties.requestId.minLength,
  ]),
  maxLaunchSourceRequestIdBytes: agreeing("launch source request id bytes", [
    schema.$defs.AgentsSetLaunchSourceParams.properties.requestId["x-utf8MaxBytes"],
    schema.$defs.AgentsApplyLaunchSourcesParams.properties.requestId["x-utf8MaxBytes"],
  ]),
  maxSavedTerminalPrograms: schema.$defs.TerminalResumeState.properties.saved.maxItems,
  maxListedCredentials: schema.$defs.CredentialsListResult.properties.items.maxItems,
  maxListedDirectoryGrants: schema.$defs.FolderGrantsListResult.properties.items.maxItems,
  maxConfiguredAgents: schema.$defs.AgentsListResult.properties.items.maxItems,
  maxRuntimeNotes: schema.$defs.AgentRuntimeStatus.properties.notes.maxItems,
  maxRuntimeNoteNames: schema.$defs.AgentRuntimeNote.properties.names.maxItems,
  maxRuntimeNoteNameBytes:
    schema.$defs.AgentRuntimeNote.properties.names.items["x-utf8MaxBytes"],
  // A drive grant's tool policy, as the share dialog budgets it: each list of
  // patterns.
  maxToolPolicyPatterns: agreeing("tool policy allow and deny lengths", [
    toolPolicy.allow.maxItems,
    toolPolicy.deny.maxItems,
  ]),
  maxToolPatternBytes: agreeing("tool policy pattern bytes", [
    toolPolicy.allow.items["x-utf8MaxBytes"],
    toolPolicy.deny.items["x-utf8MaxBytes"],
  ]),
  maxShareGrants: schema.$defs.GrantsListResult["x-maxGrants"],
  maxOfferTitleBytes:
    schema.$defs.ShareOffersCreateParams.properties.title["x-utf8MaxBytes"],
  maxOfferRelayBytes:
    schema.$defs.ShareOffersCreateParams.properties.relay["x-utf8MaxBytes"],
  maxOrgNameCharacters:
    schema.$defs.OrganizationLinkParams.properties.organizationName.maxLength,
  maxSharePage: sharePage,
  maxImageBytes: image.size.maximum,
  imageMimeTypes: image.mediaType.enum,
  maxMessageTextBytes: agreeing("message text bytes", [
    schema.$defs.SessionSendParams.properties.text["x-utf8MaxBytes"],
    schema.$defs.SessionsAddNoteParams.properties.text["x-utf8MaxBytes"],
  ]),
  maxMessageImages: arrayBound("attachments", "ImageAttachment", "maxItems"),
  maxMessageImageBytes: arrayBound("attachments", "ImageAttachment", "x-maxTotalBytes"),
  maxUploadBytes: schema.$defs.AttachmentsBeginUploadParams.properties.size.maximum,
  maxUploadedFileNameBytes:
    schema.$defs.UploadedFileAttachment.properties.name["x-utf8MaxBytes"],
  uploadedFileNamePattern: schema.$defs.UploadedFileAttachment.properties.name.pattern,
  maxMessageFiles: arrayBound("files", "LinkedFile", "maxItems"),
  maxFilePathBytes: linked.path["x-utf8MaxBytes"],
  filePathPattern: linked.path.pattern,
  maxBackgroundTaskIdBytes:
    schema.$defs.SessionTool.properties.backgroundTaskId.maxLength,
  backgroundTaskIdPattern: schema.$defs.SessionTool.properties.backgroundTaskId.pattern,
  conversationIdPattern: agreeing(
    "conversationId pattern",
    Object.entries(schema.$defs).flatMap(([name, def]) =>
      def.properties?.sessionId &&
      (def.properties.sessionId.pattern || !issueThreads.has(name))
        ? [def.properties.sessionId.pattern]
        : [],
    ),
  ),
  maxConversationTitleBytes: agreeing("conversation title bytes", [
    schema.$defs.SessionSummary.properties.title["x-utf8MaxBytes"],
    schema.$defs.SessionView.properties.title["x-utf8MaxBytes"],
  ]),
  // What a person may rename a conversation to, counted in code points.
  maxConversationRenameCharacters:
    schema.$defs.SessionsRenameParams.properties.title.maxLength,
  maxConversationPreviewBytes:
    schema.$defs.SessionSummary.properties.preview["x-utf8MaxBytes"],
  maxSyncIdBytes: schema.$defs.RecordScope.properties.receiver["x-utf8MaxBytes"],
  decimalU64Pattern: agreeing("decimal u64 pattern", [
    pageRequest.after.pattern,
    pageRequest.target.pattern,
    schema.$defs.RecordWireRecord.properties.position.pattern,
    schema.$defs.SessionsGetRecordsHeadResult.properties.head.pattern,
    schema.$defs.SessionViewCursor.properties.position.pattern,
    ...catalogueDecimalFields.map((field) => field.pattern),
  ]),
  maxDecimalU64Characters: agreeing("decimal u64 width", [
    pageRequest.after.maxLength,
    pageRequest.target.maxLength,
    schema.$defs.RecordWireRecord.properties.position.maxLength,
    schema.$defs.SessionsGetRecordsHeadResult.properties.head.maxLength,
    schema.$defs.SessionViewCursor.properties.position.maxLength,
    ...catalogueDecimalFields.map((field) => field.maxLength),
  ]),
  positiveEpochPattern: agreeing(
    "positive access epoch pattern",
    Object.values(schema.$defs).flatMap((def) =>
      def.properties?.accessEpoch?.pattern ? [def.properties.accessEpoch.pattern] : [],
    ),
  ),
  maxPositiveEpochCharacters: agreeing(
    "positive access epoch width",
    Object.values(schema.$defs).flatMap((def) =>
      def.properties?.accessEpoch?.pattern ? [def.properties.accessEpoch.maxLength] : [],
    ),
  ),
  recordPayloadPattern: schema.$defs.RecordWireRecord.properties.payload.pattern,
  minRecordPayloadEncodedCharacters:
    schema.$defs.RecordWireRecord.properties.payload.minLength,
  maxRecordPayloadEncodedCharacters:
    schema.$defs.RecordWireRecord.properties.payload.maxLength,
  maxListedConversations: schema.$defs.SessionsListResult.properties.items.maxItems,
  maxCataloguePageEntries: schema.$defs.SessionsListAllResult.properties.items.maxItems,
  maxToolStructuredContentBytes:
    schema.$defs.SessionTool.properties.structuredContent["x-utf8MaxBytes"],
  maxToolSteps: schema.$defs.SessionTool.properties.steps.maxItems,
  maxMcpNameBytes: agreeing("MCP server and tool name bytes", [
    schema.$defs.SessionMcpTool.properties.server["x-utf8MaxBytes"],
    schema.$defs.SessionMcpTool.properties.tool["x-utf8MaxBytes"],
    mcpCall.server["x-utf8MaxBytes"],
    mcpCall.tool["x-utf8MaxBytes"],
    mcpRead.server["x-utf8MaxBytes"],
    mcpMessage.server["x-utf8MaxBytes"],
    mcpContext.server["x-utf8MaxBytes"],
    messageApp.server["x-utf8MaxBytes"],
    messageApp.tool["x-utf8MaxBytes"],
  ]),
  maxUiResourceUriBytes:
    schema.$defs.SessionMcpTool.properties.resourceUri["x-utf8MaxBytes"],
  mcpAppInstanceIdPattern: schema.$defs.McpAppReference.properties.instanceId.pattern,
  // What an app may send is what its review can show and what the view
  // carries of a call the connection saw: one bound.
  maxMcpArgumentsBytes: agreeing("app arguments and review bytes", [
    mcpCall.argumentsJson["x-utf8MaxBytes"],
    schema.$defs.SessionMcpTool.properties.argumentsJson["x-utf8MaxBytes"],
  ]),
  maxOpenReviews: reviewLimit("MAX_OPEN_REVIEWS"),
  maxListedReviews: schema.$defs.SessionView.properties.permissions.maxItems,
  maxReviewEntryToolNameBytes:
    schema.$defs.SessionReviewEntry.properties.toolName["x-utf8MaxBytes"],
  maxQuestionEntryMessageBytes:
    schema.$defs.SessionQuestionEntry.properties.message["x-utf8MaxBytes"],
  maxOpenQuestions: maxOpenQuestions,
  maxIssueTitleBytes: agreeing("issue title bytes", [
    schema.$defs.IssuesCreateParams.properties.title["x-utf8MaxBytes"],
    schema.$defs.IssuesUpdateParams.properties.title["x-utf8MaxBytes"],
  ]),
  maxIssueTextBytes: agreeing("issue text bytes", [
    schema.$defs.IssuesCreateParams.properties.description["x-utf8MaxBytes"],
    schema.$defs.IssuesUpdateParams.properties.description["x-utf8MaxBytes"],
    schema.$defs.IssuesAddCommentParams.properties.body["x-utf8MaxBytes"],
  ]),
  maxArtifactNameBytes: agreeing("artifact name bytes", [
    schema.$defs.ArtifactsCreateBlankParams.properties.name["x-utf8MaxBytes"],
    schema.$defs.ArtifactsRenameParams.properties.name["x-utf8MaxBytes"],
  ]),
  maxArtifactQuoteBytes: agreeing("artifact quote bytes", [
    schema.$defs.ArtifactAnchor.properties.quote["x-utf8MaxBytes"],
    schema.$defs.SessionArtifactReference.properties.quote["x-utf8MaxBytes"],
  ]),
  artifactCommentTextPattern: agreeing("artifact comment text pattern", [
    schema.$defs.ArtifactsAddCommentParams.properties.text.pattern,
    schema.$defs.ArtifactsAddReplyParams.properties.text.pattern,
  ]),
  maxArtifactCommentTextBytes: agreeing("artifact comment text bytes", [
    schema.$defs.ArtifactsAddCommentParams.properties.text["x-utf8MaxBytes"],
    schema.$defs.ArtifactsAddReplyParams.properties.text["x-utf8MaxBytes"],
  ]),
  maxArtifactAnchorContextCharacters: agreeing("artifact anchor context characters", [
    schema.$defs.ArtifactAnchor.properties.prefix.maxLength,
    schema.$defs.ArtifactAnchor.properties.suffix.maxLength,
  ]),
  maxReviewInputBytes: permission.argumentsJson["x-utf8MaxBytes"],
  maxReviewOptions: permission.options.maxItems,
  maxReviewOptionLabelBytes:
    schema.$defs.SessionPermissionOption.properties.label["x-utf8MaxBytes"],
  maxReviewToolNameBytes: permission.toolName["x-utf8MaxBytes"],
  maxReviewBytes: agreeing("review bytes", [
    schema.$defs.ReviewsReadResult.properties.totalBytes.maximum,
    schema.$defs.ReviewsReadParams.properties.offset.maximum + 1,
  ]),
  maxReviewRangeBytes: agreeing("review range bytes", [
    schema.$defs.ReviewsReadParams.properties.maxBytes.maximum,
    schema.$defs.QuestionsReadParams.properties.maxBytes.maximum,
  ]),
  maxMcpResultBytes:
    schema.$defs.McpAppsCallToolResult.properties.resultJson["x-utf8MaxBytes"],
  // An app's message is held to what the person's own may take.
  maxMcpMessageBytes: agreeing("app message and sent message bytes", [
    mcpMessage.text["x-utf8MaxBytes"],
    schema.$defs.SessionSendParams.properties.text["x-utf8MaxBytes"],
  ]),
  // An empty message is refused at the wire, before anything is recorded.
  minMcpMessageCharacters: mcpMessage.text.minLength,
  // The turn an app's message became is a turn like any other.
  maxExecutionIdBytes: agreeing("execution identity bytes", [
    schema.$defs.McpAppsSendMessageResult.properties.turnId["x-utf8MaxBytes"],
    schema.$defs.SessionMessage.properties.turnId["x-utf8MaxBytes"],
    messageApp.turnId["x-utf8MaxBytes"],
  ]),
  // An app's context: its text and its structured content, each.
  maxMcpContextBytes: agreeing("app context bytes", [
    mcpContext.text["x-utf8MaxBytes"],
    mcpContext.structuredContentJson["x-utf8MaxBytes"],
  ]),
  maxMcpResourceUriBytes: agreeing("app resource URI bytes", [
    mcpRead.uri["x-utf8MaxBytes"],
    mcpResource.uri["x-utf8MaxBytes"],
    schema.$defs.McpInspectedUi.properties.uri["x-utf8MaxBytes"],
  ]),
  maxVoiceReadPathCharacters: schema.$defs.VoiceReadArguments.properties.path.maxLength,
  maxVoiceReadQueryCharacters: schema.$defs.VoiceReadArguments.properties.query.maxLength,
  maxVoiceReadOffset: schema.$defs.VoiceReadArguments.properties.offset.maximum,
  mcpAppMimeType: mcpResource.mediaType.const,
  maxMcpResourceBytes: mcpResource.size.maximum,
  mcpResourceDigestPattern: mcpResource.sha256.pattern,
  mcpResourceTicketPattern: mcpResource.ticket.pattern,
  mcpResourceTicketMs: mcpResource.expiresInMs.const,
  maxMcpCspDomains: agreeing(
    "app CSP list lengths",
    Object.values(schema.$defs.McpUiCsp.properties).map((list) => list.maxItems),
  ),
  maxMcpCspDomainBytes: agreeing(
    "app CSP origin bytes",
    Object.values(schema.$defs.McpUiCsp.properties).map(
      (list) => list.items["x-utf8MaxBytes"],
    ),
  ),
  maxMcpDomainBytes: mcpResource.domain["x-utf8MaxBytes"],
  maxMcpRemoteMessageCharacters:
    schema.$defs.McpRemoteErrorDetails.properties.message.maxLength,
}
for (const name of [
  "maxAuthCredentialCharacters",
  "maxProductClientIdCharacters",
  "maxProductSurfaceInstanceCharacters",
  "maxRuntimeRequestIdBytes",
  "maxCloudRequestIdBytes",
  "maxExecutablePathBytes",
  "minNativeHooksRequestIdCharacters",
  "maxNativeHooksRequestIdBytes",
  "minLaunchSourceRequestIdCharacters",
  "maxLaunchSourceRequestIdBytes",
  "maxPhysicalRecordPayloadBytes",
  "maxRecordPageRecords",
  "maxRecordPagePayloadBytes",
  "maxRecordResponseBytes",
  "maxSavedTerminalPrograms",
  "maxListedCredentials",
  "maxListedDirectoryGrants",
  "maxSharePage",
  "maxReviewRangeBytes",
  // The most reviews a view lists, the agent's and the apps' together.
  "maxListedReviews",
  "maxListedConversations",
  // How much of a tool's name a view's review entry carries.
  "maxReviewEntryToolNameBytes",
  // How much of the agent's message a view's question entry carries.
  "maxQuestionEntryMessageBytes",
  // Each part of an app's context past it is refused at the wire, before
  // anything is recorded; both together are the gateway's to bound.
  "maxMcpContextBytes",
  // An app's message shorter than it is refused at the wire, before anything
  // is recorded; a blank one is the conversation's to refuse, on record.
  "minMcpMessageCharacters",
]) {
  rustPieces.limit(`pub const ${snake(name).toUpperCase()}: usize = ${bounds[name]};\n`)
}
for (const name of [
  "maxVoiceReadPathCharacters",
  "maxVoiceReadQueryCharacters",
  "maxVoiceReadOffset",
  "maxRuntimeNotes",
  "maxRuntimeNoteNames",
]) {
  rustPieces.limit(`pub const ${snake(name).toUpperCase()}: usize = ${bounds[name]};\n`)
}
rustPieces.limit(`pub const RECHECKS_PER_WINDOW: usize = ${recheckBudget.perWindow};\n`)
rustPieces.limit(`pub const REMEMBERED_RECHECKS: usize = ${recheckBudget.remembered};\n`)
rustPieces.limit(`pub const RECHECK_WINDOW_MS: u64 = ${recheckBudget.windowMs};\n`)
rustPieces.limit(`pub const MAX_PAYLOAD_BYTES: i64 = ${maxOrdinaryResponseBytes};\n`)
rustPieces.limit(
  `pub const DECIMAL_U64_PATTERN: &str = ${JSON.stringify(bounds.decimalU64Pattern)};\n`,
)
rustPieces.limit(
  `pub const MAX_DECIMAL_U64_CHARACTERS: usize = ${bounds.maxDecimalU64Characters};\n`,
)
// An app's message past it is refused at the wire, before anything is
// recorded; and the conversation's own input bound is never larger, which the
// gateway's configuration holds to it — so it sits with the contract.
rustPieces.limit(
  `pub const MAX_MCP_MESSAGE_BYTES: usize = ${bounds.maxMcpMessageBytes};\n`,
)
for (const [name, value] of Object.entries(passiveReadTiming)) {
  rustPieces.limit(`pub const PASSIVE_${snake(name).toUpperCase()}: u64 = ${value};\n`)
}
// Pure values the gateway's own layers read (the review, the call, the read,
// the ticket), so they sit with the product contract, not the wire. The
// client's allowance and deadlines are the client's alone.
for (const name of ["reviewDeadlineMs", "callTimeoutMs", "readTimeoutMs"]) {
  rustPieces.limit(
    `pub const MCP_APP_${snake(name).toUpperCase()}: u64 = ${mcpAppCallTiming[name]};\n`,
  )
}
// The gateway's own bounds for an inspection; the client's allowance and
// deadline are the client's alone.
for (const name of ["deadlineMs", "maxToolPages", "maxUiReads", "maxConcurrent"]) {
  const type = name === "deadlineMs" ? "u64" : "usize"
  rustPieces.limit(
    `pub const MCP_SERVER_INSPECT_${snake(name).toUpperCase()}: ${type} = ${mcpServerInspect[name]};\n`,
  )
}
rustPieces.limit(
  `pub const MCP_RESOURCE_TICKET_MS: u64 = ${bounds.mcpResourceTicketMs};\n`,
)
ts += `${doc(
  "Passive source and delivery deadlines. The minimum request deadline is their sum and the travel time of every method; clients raise shorter configured timeouts to this floor.",
)}export const passiveReadTiming = ${JSON.stringify(passiveReadTiming)} as const\n`
ts += `${doc(
  "How long an MCP App's calls can take the gateway: a destructive tool's review waits up to reviewDeadlineMs for the person, then the call itself up to callTimeoutMs; a resource read up to readTimeoutMs; clientAllowanceMs covers audit writes, the response and scheduling. callDeadlineMs is reviewDeadlineMs + callTimeoutMs + clientAllowanceMs. callDeadlineMs is the time limit of the methods, and a client waits the travel time longer, for mcpApps.callTool and mcpApps.sendMessage, each of which can wait on a review, and for mcpApps.getResource and mcpApps.setModelContext too, whose own steps fit within it; giving up sooner would drop an answer the gateway may still send. These bound a request to an open conversation. A closed one is opened first, the agent's launch and startup, and only then does the request's own budget, a review's among them, begin. No published deadline covers that opening, so a client that gives up then may still drop an answer the gateway sends later.",
)}export const mcpAppCallTiming = ${JSON.stringify(mcpAppCallTiming)} as const\n`
ts += `${doc(
  "How mcpServers.check is bounded: one inspection runs at most deadlineMs, reads at most maxToolPages pages of tools and maxUiReads UI resources, and at most maxConcurrent run at once. The method's time limit is requestDeadlineMs, the deadline plus clientAllowanceMs for stopping the server, the audit records and the response; a client waits the travel time longer.",
)}export const mcpServerInspect = ${JSON.stringify(mcpServerInspect)} as const\n`
ts += `${doc(
  "The SDK's rules for a stored MCP server, as x-mcpServerRules publishes them: at most maxServers servers, the managed one included; a name of 1 to nameMaxBytes bytes; at most maxArgs arguments of at most argMaxBytes bytes each; a variable name of 1 to environmentNameMaxBytes bytes. The gateway refuses past them (mcp_server_invalid); a client may refuse early by reading these.",
)}export const mcpServerRules = ${JSON.stringify(mcpServerRules)} as const\n`
ts += `${doc(
  "A channel's bounds, as x-channelRules publishes them: at most maxChannels per person; a name of 1 to maxNameChars characters once trimmed; notes of at most maxNotesBytes bytes; at most maxResources files and folders of at most maxResourceBytes bytes of paths in all; each path at most maxPathBytes bytes. The gateway refuses past them (invalid_request, project_limit_reached); a client may refuse early by reading these.",
)}export const channelRules = ${JSON.stringify(channelRules)} as const\n`
ts += `${doc(
  "Bounds the product schema puts on attachments and conversations, generated from it so no copy of a number can drift.",
)}export const bounds = ${JSON.stringify(bounds)} as const\n`
const followedKinds = schema.$defs.SessionsFollowParams.properties.kinds
if (
  !Number.isSafeInteger(followedKinds.minItems) ||
  followedKinds.minItems < 1 ||
  !Number.isSafeInteger(followedKinds.maxItems) ||
  followedKinds.maxItems < followedKinds.minItems ||
  followedKinds.uniqueItems !== true
)
  throw new Error("Invalid bounds of the followed event kinds")
rustPieces.limit(
  `pub const MIN_FOLLOWED_EVENT_KINDS: usize = ${followedKinds.minItems};\n`,
)
rustPieces.limit(
  `pub const MAX_FOLLOWED_EVENT_KINDS: usize = ${followedKinds.maxItems};\n`,
)
ts += `/** Kind/metadata relationships derived from SessionEvent's JSON Schema conditionals. */\nexport const conversationEventMetadataRules = ${JSON.stringify(eventMetadataRules(schema))} as const\n`
for (const [kind, entries] of [
  ["Method", productMethods],
  ["Event", manifest.events],
]) {
  const key = (name) =>
    name
      .split(".")
      .map((part) => part[0].toUpperCase() + part.slice(1))
      .join("")
  ts += `export const Product${kind} = ${JSON.stringify(Object.fromEntries(Object.keys(entries).map((name) => [key(name), name])))} as const\n`
}
rustPieces.shared(
  rustWireShapes(schema.$defs, [
    "ConnectionChallenge",
    "ConnectionAuthenticateParams",
    "ConnectionReady",
  ]),
)
rustPieces.limit(
  `pub const PRODUCT_HANDSHAKE_METHOD: &str = ${JSON.stringify(manifest.handshakeMethod)};\n`,
)
rustPieces.shape("PluginRight", appRightConversionsRust(rights))
ts += appRightsIncludedTs(rights)
ts += permissionsTs(permissions)
ts += `export const ProductHandshakeMethod = ${JSON.stringify(manifest.handshakeMethod)} as const
export const productReadyMethods = ${JSON.stringify(readyMethods)} as const
`
ts += `${doc(
  "The grant each product method asks Cedar for, generated from protocol/product/manifest.json. null means another owner admits the method: the handshake or connection.get. What a person works with has a permission for each thing, such as sessions.change or issues.read; reading what is stored of a chat asks for sessions.history; administration has its own permission for each thing too, such as plugins.manage or machines.manage.",
)}export const productMethodGrants = ${JSON.stringify(methodGrants(productMethods))} as const\n`
rustPieces.limit(`pub const PRODUCT_VERSION: u64 = ${manifest.version};\n`)
rustPieces.limit(
  `pub const PRODUCT_SESSION_PATH: &str = ${JSON.stringify(manifest.path)};\n`,
)
const productAnswerShapes = answerShapes(schema.$defs, productMethods, manifest.events)
const answerShapesTs = await format(answerShapesTypescript(productAnswerShapes), {
  ...(await resolveConfig(resolve(root, "prettier.config.js"))),
  parser: "typescript",
})
ts = await format(ts, {
  ...(await resolveConfig(resolve(root, "prettier.config.js"))),
  parser: "typescript",
})
const rustFiles = [
  ...rustPieces.files({
    methods: productMethods,
    facts,
    names,
    errorDetails,
  }),
  [
    productOutputs.gatewayMethods,
    gatewayMethodsRust({
      methods: productMethods,
      facts,
      ready: readyMethods,
      names,
      rights,
    }),
  ],
].map(([path, source]) => {
  const formatted = spawnSync("rustfmt", ["--edition", "2021"], {
    input: source,
    encoding: "utf8",
  })
  if (formatted.status !== 0) throw new Error(`${path}: ${formatted.stderr}`)
  return [path, formatted.stdout]
})
const formattedValues = spawnSync("rustfmt", ["--edition", "2021"], {
  input: rustValues(sharedErrors, productLanes, errorFields, timeLimits.common, {
    methods: productMethods,
    facts,
  }),
  encoding: "utf8",
})
if (formattedValues.status !== 0) throw new Error(formattedValues.stderr)
const methodMapTs = await format(
  `/* eslint-disable */\n/* Generated from protocol/product/manifest.json. Do not edit. */\n${typescriptMethodMap(productMethods, facts)}${typescriptSharedErrors(sharedErrors)}`,
  {
    ...(await resolveConfig(resolve(root, "prettier.config.js"))),
    parser: "typescript",
  },
)
const methodRulesTs = await format(
  `/* eslint-disable */\n/* Generated from protocol/product/method-facts.json. Do not edit. */\n${typescriptMethodRules(facts, timeLimits.common)}`,
  {
    ...(await resolveConfig(resolve(root, "prettier.config.js"))),
    parser: "typescript",
  },
)
const formattedRights = spawnSync("rustfmt", ["--edition", "2021"], {
  input: appRightsRust(rights),
  encoding: "utf8",
})
if (formattedRights.status !== 0) throw new Error(formattedRights.stderr)
const formattedPermissions = spawnSync("rustfmt", ["--edition", "2021"], {
  input: permissionsRust(permissions),
  encoding: "utf8",
})
if (formattedPermissions.status !== 0) throw new Error(formattedPermissions.stderr)
// The Rust 1.85 native host consumes the same closed vault vocabulary without
// linking the newer gateway/client crates. Lists remain owned by this schema.
const nativeVaultEnums = {
  VAULT_STATES: schema.$defs.VaultState.enum,
  VAULT_ERROR_CODES: schema.$defs.VaultErrorCode.enum,
  VAULT_PASSPHRASE_CHANGE_STATES: schema.$defs.VaultPassphraseChangeState.enum,
}
const nativeVaultSource = `// Generated by scripts/generate-product-protocol.mjs; do not edit.\n${Object.entries(
  nativeVaultEnums,
)
  .map(
    ([name, values]) =>
      `pub const ${name}: &[&str] = &[${values.map((value) => JSON.stringify(value)).join(",")}];`,
  )
  .join("\n")}\n`
const formattedNativeVault = spawnSync("rustfmt", ["--edition", "2021"], {
  input: nativeVaultSource,
  encoding: "utf8",
})
if (formattedNativeVault.status !== 0) throw new Error(formattedNativeVault.stderr)
const surfaceCatalog = buildSurfaceCatalog({
  manifest,
  schema,
  exclusions: JSON.parse(
    readFileSync(resolve(root, "protocol/product/surface-exclusions.json"), "utf8"),
  ),
  hints: surfaceHints,
})
const surfaceCatalogJson = await format(JSON.stringify(surfaceCatalog), {
  ...(await resolveConfig(resolve(root, "prettier.config.js"))),
  parser: "json",
})
const methodGroupsTs = await format(
  `/* eslint-disable */\n/* Generated from protocol/product/manifest.json and names.json. Do not edit. */\n${typescriptGroups(methodGroups({ methods: manifest.methods, handshakeMethod: manifest.handshakeMethod, names }))}`,
  {
    ...(await resolveConfig(resolve(root, "prettier.config.js"))),
    parser: "typescript",
  },
)
const outputs = [
  [productOutputs.surfaceCatalog, surfaceCatalogJson],
  [productOutputs.nativeVault, formattedNativeVault.stdout],
  [productOutputs.pairingRust, pairing.rust],
  [
    productOutputs.pairingSchema,
    await format(JSON.stringify(pairing.schema), {
      ...(await resolveConfig(resolve(root, "prettier.config.js"))),
      parser: "json",
    }),
  ],
  ...(schemaOutput === undefined ? [] : [[productOutputs.schema, schemaOutput]]),
  [productOutputs.typescript, ts],
  [productOutputs.answerShapes, answerShapesTs],
  [productOutputs.methodMap, methodMapTs],
  [productOutputs.methodRules, methodRulesTs],
  [productOutputs.methodGroups, methodGroupsTs],
  ...rustFiles,
  [productOutputs.rustValues, formattedValues.stdout],
  [productOutputs.appRights, formattedRights.stdout],
  [productOutputs.permissions, formattedPermissions.stdout],
]
for (const [path, contents] of outputs) {
  const target = resolve(root, path)
  if (process.argv.includes("--check")) {
    if (readFileSync(target, "utf8") !== contents)
      throw new Error(`Generated product protocol is stale: ${path}`)
  } else {
    mkdirSync(dirname(target), { recursive: true })
    writeFileSync(target, contents)
  }
}

function endsAFollow(method) {
  return method === "follows.stop"
}

function methodCatalog(methods) {
  if (!methods || typeof methods !== "object" || Array.isArray(methods))
    throw new Error("Product manifest methods must be an object")
  const catalog = {}
  for (const [method, spec] of Object.entries(methods)) {
    if (!spec || typeof spec !== "object" || Array.isArray(spec))
      throw new Error(`Product method ${method} must declare params, a grant and a lane`)
    for (const key of Object.keys(spec)) {
      if (
        key !== "params" &&
        key !== "grant" &&
        key !== "lane" &&
        key !== "result" &&
        key !== "change" &&
        key !== "guest" &&
        key !== "right" &&
        key !== "everyCaller"
      )
        throw new Error(`Product method ${method} has unknown field ${key}`)
    }
    if (!Object.hasOwn(spec, "lane") || !productLanes.includes(spec.lane))
      throw new Error(
        `Product method ${method} has no declared lane (one of ${productLanes.join(", ")})`,
      )
    if (!Object.hasOwn(spec, "grant"))
      throw new Error(`Product method ${method} has no declared grant`)
    if (!Object.hasOwn(spec, "params"))
      throw new Error(`Product method ${method} must declare params`)
    if (spec.result === undefined || spec.result === null)
      throw new Error(`Product method ${method} must declare its result`)
    const params = spec.params
    const grant = spec.grant
    if (params !== null && typeof params !== "string")
      throw new Error(`Product method ${method} params must name a schema or be null`)
    if (grant !== null && (typeof grant !== "string" || grant.length === 0))
      throw new Error(`Product method ${method} has no declared grant`)
    const follows =
      Object.hasOwn(schema.$defs[spec.params]?.properties ?? {}, "followId") &&
      !endsAFollow(method)
    if (Object.hasOwn(spec, "change") !== follows)
      throw new Error(
        `Product method ${method}: a follow, and only one, names its change`,
      )
    if (Object.hasOwn(spec, "change") && typeof spec.change !== "string")
      throw new Error(`Product method ${method} change must name a schema`)
    if (Object.hasOwn(spec, "guest") && spec.guest !== true)
      throw new Error(`Product method ${method} guest must be true or absent`)
    if (
      Object.hasOwn(spec, "everyCaller") &&
      (spec.everyCaller !== true || Object.hasOwn(spec, "right") || grant !== null)
    )
      throw new Error(
        `Product method ${method} everyCaller must be true, with no grant and no right, or absent`,
      )
    catalog[method] = {
      params,
      grant,
      lane: spec.lane,
      result: spec.result,
      ...(Object.hasOwn(spec, "change") ? { change: spec.change } : {}),
      guest: spec.guest === true,
      everyCaller: spec.everyCaller === true,
    }
  }
  return catalog
}

/** @param {Record<string, { grant: string | null }>} methods */
function methodGrants(methods) {
  return Object.fromEntries(
    Object.entries(methods).map(([method, spec]) => [method, spec.grant]),
  )
}
