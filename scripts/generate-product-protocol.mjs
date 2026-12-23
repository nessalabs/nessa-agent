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
  pairingArrayOwner,
  pairingValueSchema,
} from "./product-protocol/pairing-values.mjs"
import { rustWireShapes } from "./product-protocol/rust-wire-shapes.mjs"
import {
  validateExternalRustTypes,
  validateRefusedNulls,
} from "./product-protocol/rust-types.mjs"
import { eventMetadataRules } from "./product-protocol/event-metadata.mjs"
import { pairingDirectory, productOutputs } from "./product-protocol/outputs.mjs"
import {
  permissionsRust,
  permissionsTs,
  phonePermissions,
  workPermissions,
} from "./product-protocol/permissions.mjs"
import { buildSurfaceCatalog } from "./product-protocol/surface-catalog.mjs"
import {
  answerShapes,
  answerShapesTypescript,
} from "./product-protocol/answer-shapes.mjs"
import { errorEnumsByMethod } from "./product-protocol/method-errors.mjs"
import { methodGroups, typescriptGroups } from "./product-protocol/method-groups.mjs"
import { methodFacts, typescriptMethodRules } from "./product-protocol/method-facts.mjs"
import {
  commonTimeLimits,
  ownedTimeLimits,
  rustTimeLimit,
} from "./product-protocol/time-limits.mjs"
import {
  methodTypeName,
  errorDetailShapes,
  ownErrorDetails,
  rustMethodTypes,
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
  methodRightRust,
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
  "IssueHandOffParams",
  "IssueSetHelperParams",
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
const work = workPermissions(names, manifest.methods)
const phone = phonePermissions(names, manifest.methods)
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
  if (!["methods", "sharedErrorDetails", "errorDetails", "timeLimits"].includes(key))
    throw new Error(`Unknown key ${key} in protocol/product/method-facts.json`)
const errorFields = sharedErrorFields(
  factTable.sharedErrorDetails,
  sharedErrors,
  schema.$defs,
)
const errorEnums = errorEnumsByMethod(Object.keys(productMethods), schema.$defs)
const errorDetails = ownErrorDetails(factTable.errorDetails, schema.$defs, errorEnums)
const detailShapes = errorDetailShapes(errorDetails)
const readyMethods = Object.keys(productMethods).filter(
  (method) => method !== manifest.handshakeMethod,
)
const ownedSchema = JSON.stringify(schema)
const core = coreWireContract(root)
applyCoreWireBounds(schema, core)
publishAppRights(schema, rights)
schema.$defs.ConversationListResult.properties.sharedConversationIds.maxItems =
  core.catalogue_max_entries
// Pairing identity, key and code widths have one owner: Auth's wire-values.json.
schema.$defs = derivePairingValues(schema, pairingValues).schema.$defs
schema.$defs.ProductSessionReady.properties.methods.maxItems = readyMethods.length
schema.$defs.ProductSessionReady.properties.grants.maxItems =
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

// How long, how far and how many at once mcpServers.inspect runs, with one
// owner: the gateway reads the bounds as generated constants, and the client
// waits the deadline plus its allowance (the server's stop and the audit
// records come after the deadline).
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
  sharedErrors,
  methods: productMethods,
  errorEnums,
  defs: schema.$defs,
  hints: surfaceHints,
  names,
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
      "nessa-agent-engine/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVERS",
    ],
    nameMaxBytes: [
      "nessa-agent-engine/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_NAME_BYTES",
    ],
    maxArgs: [
      "nessa-agent-engine/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_ARGS",
    ],
    argMaxBytes: [
      "nessa-agent-engine/src/agent_execution/mcp_servers/server.rs",
      "MAX_MCP_SERVER_ARG_BYTES",
    ],
    environmentNameMaxBytes: [
      "nessa-agent-engine/src/agent_execution/mcp_servers/launch.rs",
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
validateExternalRustTypes(schema.$defs)
validateRefusedNulls(schema.$defs)
const externalRustTypes = new Set()
const sharedRustReferences = new Set()
const rustTypeName = (value) => value.split("::").at(-1)
function type(node, rust) {
  // A pairing byte array is the owner's fixed width, so serde refuses any other length.
  const pairingOwner = pairingArrayOwner(node)
  if (pairingOwner) {
    if (!rust) return "number[]"
    externalRustTypes.add(pairingOwner)
    return `[u8; ${rustTypeName(pairingOwner)}::LENGTH]`
  }
  if (node.tsType === "unknown") return rust ? "serde_json::Value" : "unknown"
  if (node.$ref) {
    const name = node.$ref.split("/").at(-1)
    const externalType = schema.$defs[name]["x-rust-type"]
    if (rust && !externalType && sharedOutcomes.has(name)) sharedRustReferences.add(name)
    if (rust && externalType) externalRustTypes.add(externalType)
    return rust ? (externalType ? rustTypeName(externalType) : name) : name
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
let rs =
  "//! Generated from protocol/product/v1.json and manifest.json. Do not edit.\n//! Bounds are validated at the transport boundary; these are payload types only.\n//! Variant names are the schema's wire spellings, so a shared prefix is the wire's.\n#![allow(dead_code, clippy::enum_variant_names)]\nuse std::time::Duration;\n\nuse nessa_product_values::{Method, ProductLane, TimeLimit};\nuse serde::{Deserialize, Serialize};\nuse serde_json::Value;\nuse super::methods;\n"
// ConversationErrorCode is named by MCP app audit — a refused call, an app's
// message answered and not sent — and by the product wire.
// It has no payload field, so it is published here with the other outcome
// codes an application module may import.
const sharedOutcomes = new Set([
  "SessionCloseReason",
  "RecordReadErrorCode",
  "CatalogueReadErrorCode",
  "ConversationErrorCode",
])
// Outcome enums referenced by typed payload fields serialize through Serde.
// Unreferenced code vocabularies and close-policy enums also expose string codes.
const payloadOutcomes = new Set(
  Object.values(schema.$defs).flatMap((definition) =>
    Object.values(definition.properties ?? {}).flatMap((field) =>
      typeof field.$ref === "string" && field.$ref.startsWith("#/$defs/")
        ? [field.$ref.slice("#/$defs/".length)]
        : [],
    ),
  ),
)
let contractRs =
  "//! Pure product outcome values generated from protocol/product/v1.json. Do not edit.\nuse serde::{Deserialize, Serialize};\n"
rs += "__SHARED_RUST_IMPORTS__"
rs += "__EXTERNAL_RUST_IMPORTS__"
for (const [name, def] of Object.entries(schema.$defs)) {
  ts += doc(def.description)
  if (def.enum) {
    const pascal = (value) =>
      value
        .split(/[_.-]/)
        .map((p) => p[0].toUpperCase() + p.slice(1))
        .join("")
    ts += `export const ${name} = ${JSON.stringify(Object.fromEntries(def.enum.map((v) => [pascal(v), v])))} as const\nexport type ${name} = typeof ${name}[keyof typeof ${name}]\n`
    let enumRs = ""
    enumRs += `#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]\npub enum ${name} {${def.enum.map((value) => `#[serde(rename = ${JSON.stringify(value)})] ${pascal(value)}`).join(",")}}\n`
    // Shared payload outcomes need no separate string-code API.
    if (!sharedOutcomes.has(name) || !payloadOutcomes.has(name) || def["x-close-policy"])
      enumRs += `impl ${name} { pub fn as_str(self) -> &'static str { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${JSON.stringify(v)}`).join(",")} } } }\n`
    if (def["x-close-policy"]) {
      ts += `export const sessionClosePolicy = ${JSON.stringify(def["x-close-policy"])} as const\n`
      enumRs += `impl ${name} { pub fn web_socket_code(self) -> u16 { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${def["x-close-policy"][v].webSocketCode}`).join(",")} } } pub fn retryable(self) -> bool { match self {${def.enum.map((v) => `Self::${pascal(v)} => ${def["x-close-policy"][v].retryable}`).join(",")} } } }\n`
    }
    if (sharedOutcomes.has(name)) contractRs += enumRs
    else rs += enumRs
    continue
  }
  // A reusable integer definition keeps request and response bounds under
  // one schema owner, like named string definitions below.
  if (def.type === "integer" && !def.properties) {
    ts += `export type ${name} = ${type(def, false)}\n`
    rs += `pub type ${name} = ${type(def, true)};\n`
    continue
  }
  if (def.type === "string" && !def.properties) {
    ts += `export type ${name} = string\n`
    rs += `pub type ${name} = String;\n`
    continue
  }
  ts += `export interface ${name} {\n`
  const externalRust = Boolean(def["x-rust-type"])
  if (!externalRust)
    rs += `#[derive(${detailShapes.has(name) ? "Debug, Clone, PartialEq, Eq, " : ""}Deserialize, Serialize)]\n#[serde(rename_all = "camelCase", deny_unknown_fields)]\npub struct ${name} {\n`
  for (const [field, node] of Object.entries(def.properties)) {
    const optional = !def.required.includes(field)
    ts += doc(node.description)
    ts += `  ${field}${optional ? "?" : ""}: ${type(node, false)}\n`
    if (!externalRust)
      // A required field that may be null must still be present: serde reads
      // a missing `Option` as `None` unless told otherwise.
      rs += `${optional ? `#[serde(default, ${node["x-refuses-null"] ? 'deserialize_with = "super::present", ' : ""}skip_serializing_if = "Option::is_none")]\n` : Array.isArray(node.type) || nullableReference(node) ? '#[serde(deserialize_with = "Option::deserialize")]\n' : ""}pub ${rustField(field)}: ${optional ? `Option<${type(node, true).replace(/^Option<(.*)>$/, "$1")}>` : type(node, true)},\n`
  }
  ts += "}\n"
  if (!externalRust) rs += "}\n"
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
const maxPeers = schema.$defs.PeerListResult.properties.items.maxItems
if (!Number.isSafeInteger(maxPeers) || maxPeers <= 0)
  throw new Error("Invalid peer list bound")
rs += `pub const MAX_PEERS: usize = ${maxPeers};\n`
// The most projects one issue.counts list names: every channel a person may
// keep and the default one must fit, since a list is sent whole or not at all.
const maxIssueCountsProjects = schema.$defs.IssueCounts.properties.projects.maxItems
const maxChannels = schema["x-channelRules"]?.maxChannels
if (
  !Number.isSafeInteger(maxIssueCountsProjects) ||
  !Number.isSafeInteger(maxChannels) ||
  maxIssueCountsProjects < maxChannels + 1
)
  throw new Error("Invalid issue counts bound")
rs += `pub const MAX_ISSUE_COUNTS_PROJECTS: usize = ${maxIssueCountsProjects};\n`
ts += `export const maxIssueCountsProjects = ${maxIssueCountsProjects} as const\n`
ts += `export const nessaRelay = ${JSON.stringify(nessaRelay)} as const\n`
// Subscription capacity and delivery deadline are product policy too: the
// server reads these constants, and the desktop keeps within the same limit.
const subscriptionLimits = schema["x-subscriptionLimits"]
const subscriptionLimitNames = [
  "conversationTargets",
  "listTargets",
  "grantTargets",
  "issueTargets",
  "deliveryTimeoutMs",
]
for (const name of subscriptionLimitNames) {
  if (
    !subscriptionLimits ||
    !Object.hasOwn(subscriptionLimits, name) ||
    !Number.isSafeInteger(subscriptionLimits[name]) ||
    subscriptionLimits[name] <= 0
  )
    throw new Error(`Invalid subscription limit: ${name}`)
}
if (Object.keys(subscriptionLimits).length !== subscriptionLimitNames.length)
  throw new Error("Invalid subscription limit: unknown policy key")
rs += `pub const MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS: usize = ${subscriptionLimits.conversationTargets};\n`
rs += `pub const MAX_CONNECTION_LIST_SUBSCRIPTIONS: usize = ${subscriptionLimits.listTargets};\n`
rs += `pub const MAX_CONNECTION_GRANT_SUBSCRIPTIONS: usize = ${subscriptionLimits.grantTargets};\n`
rs += `pub const MAX_CONNECTION_ISSUE_SUBSCRIPTIONS: usize = ${subscriptionLimits.issueTargets};\n`
rs += `pub const SUBSCRIPTION_DELIVERY_TIMEOUT_MS: u64 = ${subscriptionLimits.deliveryTimeoutMs};\n`
ts += `export const subscriptionLimits = ${JSON.stringify(subscriptionLimits)} as const\n`
const followLimits = schema["x-followLimits"]
for (const name of ["follows", "readsAtOnce", "askAgainMs"])
  if (!Number.isSafeInteger(followLimits?.[name]) || followLimits[name] <= 0)
    throw new Error(`Invalid follow limit: ${name}`)
if (Object.keys(followLimits).length !== 3) throw new Error("Unknown follow limit")
rs += `pub const MAX_CONNECTION_FOLLOWS: usize = ${followLimits.follows};\n`
rs += `pub const MAX_CONNECTION_FOLLOW_READS: usize = ${followLimits.readsAtOnce};\n`
rs += `pub const FOLLOW_ASK_AGAIN_MS: u64 = ${followLimits.askAgainMs};\n`
const backgroundId = schema.$defs.ConversationTool.properties.backgroundTaskId
contractRs += `pub const BACKGROUND_TASK_ID_PATTERN: &str = ${JSON.stringify(backgroundId.pattern)};\n`
contractRs += `pub const MIN_BACKGROUND_TASK_ID_CHARACTERS: usize = ${backgroundId.minLength};\n`
contractRs += `pub const MAX_BACKGROUND_TASK_ID_CHARACTERS: usize = ${backgroundId.maxLength};\n`
const subscriptionId = schema.$defs.ConversationSubscriptionId
if (
  typeof subscriptionId.pattern !== "string" ||
  !Number.isSafeInteger(subscriptionId.minLength) ||
  !Number.isSafeInteger(subscriptionId.maxLength) ||
  subscriptionId.minLength < 1 ||
  subscriptionId.maxLength < subscriptionId.minLength
)
  throw new Error("Invalid subscription ID publication")
// Published so the client checks the identities a frame names. Rust and
// TypeScript both read these; neither retypes the schema.
ts += `export const conversationSubscriptionIdPattern = ${JSON.stringify(subscriptionId.pattern)} as const\n`
rs += `pub const CONVERSATION_SUBSCRIPTION_ID_PATTERN: &str = ${JSON.stringify(subscriptionId.pattern)};\n`
rs += `pub const MIN_CONVERSATION_SUBSCRIPTION_ID_CHARACTERS: usize = ${subscriptionId.minLength};\n`
rs += `pub const MAX_CONVERSATION_SUBSCRIPTION_ID_CHARACTERS: usize = ${subscriptionId.maxLength};\n`
const incarnation = schema.$defs.ConversationViewCursor.properties.incarnation
if (
  !Number.isSafeInteger(incarnation.minLength) ||
  !Number.isSafeInteger(incarnation.maxLength) ||
  incarnation.minLength < 1 ||
  incarnation.maxLength < incarnation.minLength
)
  throw new Error("Invalid view cursor publication")
ts += `export const maxViewCursorIncarnationLength = ${incarnation.maxLength} as const\n`
rs += `pub const MIN_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = ${incarnation.minLength};\n`
rs += `pub const MAX_VIEW_CURSOR_INCARNATION_CHARACTERS: usize = ${incarnation.maxLength};\n`
const library = schema.$defs.ArtifactLibraryParams.properties
const libraryResult = schema.$defs.ArtifactLibraryResult
if (
  !Number.isSafeInteger(library.limit.maximum) ||
  !Number.isSafeInteger(library.limit["x-default"]) ||
  library.limit["x-default"] < library.limit.minimum ||
  library.limit["x-default"] > library.limit.maximum ||
  libraryResult.properties.rows.maxItems !== library.limit.maximum ||
  !Number.isSafeInteger(library.query.maxLength) ||
  !Number.isSafeInteger(libraryResult["x-pageBytes"])
)
  throw new Error("Invalid Library page publication")
rs += `pub const MAX_LIBRARY_PAGE: usize = ${library.limit.maximum};\n`
rs += `pub const DEFAULT_LIBRARY_PAGE: usize = ${library.limit["x-default"]};\n`
rs += `pub const MAX_LIBRARY_QUERY_CHARS: usize = ${library.query.maxLength};\n`
rs += `pub const LIBRARY_PAGE_BYTES: usize = ${libraryResult["x-pageBytes"]};\n`
ts += `export const maxLibraryPage = ${library.limit.maximum} as const\n`
ts += `export const maxLibraryQueryCharacters = ${library.query.maxLength} as const\n`
const transcriptStates = schema.$defs.ConversationView.properties.transcriptState.enum
if (
  !Array.isArray(transcriptStates) ||
  transcriptStates.length === 0 ||
  transcriptStates.some((state) => typeof state !== "string" || state.length === 0) ||
  new Set(transcriptStates).size !== transcriptStates.length
)
  throw new Error("Invalid transcript state publication")
ts += `export const transcriptStates = ${JSON.stringify(transcriptStates)} as const\n`
rs += `/// Published \`transcriptState\` values. A view carrying any other is outside the contract.\npub const TRANSCRIPT_STATES: &[&str] = &[${transcriptStates.map((state) => JSON.stringify(state)).join(", ")}];\n`
const image = schema.$defs.ImageAttachment.properties
const mcpCall = schema.$defs.McpCallToolParams.properties
const mcpRead = schema.$defs.McpReadResourceParams.properties
const mcpResource = schema.$defs.McpReadResourceResult.properties
const mcpMessage = schema.$defs.McpSendMessageParams.properties
const mcpContext = schema.$defs.McpUpdateModelContextParams.properties
const messageApp = schema.$defs.ConversationMessageApp.properties
const linked = schema.$defs.LinkedFile.properties
// Named for what a reader of the client says, not for the schema's field paths.
const catalogueDecimalFields = [
  schema.$defs.CatalogueEntryKey.properties.creation,
  schema.$defs.CatalogueDescriptor.properties.revision,
  schema.$defs.CataloguePass.properties.completed,
  schema.$defs.CataloguePass.properties.boundary,
  schema.$defs.CataloguePass.properties.generation,
  schema.$defs.ConversationCatalogueHeadResult.properties.head,
  schema.$defs.ConversationObserveCursor.properties.boundary,
  schema.$defs.ConversationObserveCursor.properties.creation,
]
const toolPolicy = schema.$defs.ConversationToolPolicy.properties
const sharePage = agreeing("conversation.shares page size", [
  schema.$defs.ConversationSharesParams.properties.pageSize.maximum,
  schema.$defs.ConversationSharesResult.properties.items.maxItems,
])
if (!Number.isSafeInteger(schema.$defs.ConversationSharesResult["x-maxGrants"]))
  throw new Error("ConversationSharesResult must publish x-maxGrants")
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
const permission = schema.$defs.ConversationPermission.properties
// A view lists every review the agent holds open and every app review beside
// them; the gateway holds the second number and asserts the sum where it
// lists them (`MAX_LISTED_REVIEWS`).
if (
  !(
    schema.$defs.ConversationView.properties.permissions.maxItems >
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
if (schema.$defs.ConversationView.properties.questions.maxItems !== maxOpenQuestions)
  throw new Error(
    "The product schema's question list drifted from the SDK's MAX_OPEN_QUESTIONS",
  )
for (const [published, constant] of [
  [permission.options.maxItems, "MAX_REVIEW_OPTIONS"],
  [
    schema.$defs.ConversationPermissionOption.properties.label["x-utf8MaxBytes"],
    "MAX_REVIEW_OPTION_LABEL_BYTES",
  ],
  [permission.toolName["x-utf8MaxBytes"], "MAX_REVIEW_TOOL_NAME_BYTES"],
]) {
  if (published !== reviewLimit(constant))
    throw new Error(
      `The product schema's review bound drifted from the SDK's ${constant}`,
    )
}
const maxTabUrlBytes = Number(
  readFileSync(resolve(root, "crates/nessa-gateway/src/product/app_tabs.rs"), "utf8")
    .match(/pub const MAX_TAB_URL_BYTES: usize = ([0-9_]+);/)?.[1]
    .replaceAll("_", ""),
)
if (schema.$defs.TabOpenParams.properties.url["x-utf8MaxBytes"] !== maxTabUrlBytes)
  throw new Error("The product schema's tab address bound drifted from MAX_TAB_URL_BYTES")
// A plan's length has one owner: the SDK's `PlanProgress::MAX_STEPS`. The
// schema publishes it on each count, and the client reads it from `bounds`.
const planSteps = (() => {
  const owned = Number(
    readFileSync(
      resolve(root, "crates/nessa-agent-engine/src/agent_execution/executions/events.rs"),
      "utf8",
    )
      .match(/pub const MAX_STEPS: u16 = ([0-9_]+);/)?.[1]
      .replaceAll("_", ""),
  )
  if (!Number.isSafeInteger(owned))
    throw new Error("SDK PlanProgress::MAX_STEPS is not readable")
  const plan = schema.$defs.ConversationPlanProgress.properties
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
    schema.$defs.ArtifactVersionsResult.properties.versions.maxItems !== owned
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
    d.ConversationArtifactReference.properties.quote.maxLength !== quote ||
    d.ConversationArtifactReference.properties.quote["x-utf8MaxBytes"] !== quote ||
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
    schema.$defs.ArtifactCommentsResult.properties.comments.maxItems !==
      ownedConstant(comments, "PAGE_THREADS", "usize") ||
    schema.$defs.ArtifactComment.properties.replies.maxItems !== replies ||
    schema.$defs.ArtifactComment.properties.replyCount.maximum !== replies ||
    schema.$defs.ArtifactRepliesResult.properties.replies.maxItems !== replies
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
    d.AppTransfer.properties.size.maximum,
    d.AppsTransferBeginParams.properties.size.maximum,
    d.AppsTransferWriteParams.properties.offset.maximum,
    d.AppsTransferWriteResult.properties.received.maximum,
    d.AppsTransferReadParams.properties.offset.maximum,
    d.AppsTransferReadResult.properties.offset.maximum,
  ])
  const partBytes = d.AppsTransferReadParams.properties.maxBytes.maximum
  agreeing("app transfer part base64", [
    Math.ceil(partBytes / 3) * 4,
    d.AppsTransferWriteParams.properties.data.maxLength,
    d.AppsTransferReadResult.properties.data.maxLength,
  ])
  if (!Number.isSafeInteger(maxBytes) || !Number.isSafeInteger(partBytes))
    throw new Error("Invalid app transfer bounds")
  return { maxBytes, partBytes }
})()
rs += `pub const MAX_APP_TRANSFER_BYTES: u64 = ${appTransfer.maxBytes};\n`
rs += `pub const MAX_APP_TRANSFER_PART_BYTES: usize = ${appTransfer.partBytes};\n`
// The gateway refuses a principal id over this many UTF-8 bytes; a caller that
// builds one (an outside app's key) clips to it.
const maxPrincipalIdBytes = schema.$defs.ProductPrincipal.properties.id["x-utf8MaxBytes"]
if (!Number.isSafeInteger(maxPrincipalIdBytes) || maxPrincipalIdBytes <= 0)
  throw new Error("Invalid principal id bound")
rs += `pub const MAX_PRINCIPAL_ID_BYTES: usize = ${maxPrincipalIdBytes};\n`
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
  maxReadyMethods: schema.$defs.ProductSessionReady.properties.methods.maxItems,
  maxAuthCredentialCharacters:
    schema.$defs.SessionAuthenticateParams.properties.credential.maxLength,
  maxProductClientIdCharacters:
    schema.$defs.ProductClientMetadata.properties.id.maxLength,
  maxProductSurfaceInstanceCharacters:
    schema.$defs.ProductSurface.properties.instance.maxLength,
  maxPhysicalRecordPayloadBytes,
  maxRecordPageRecords: pageRequest.maxRecords.maximum,
  maxRecordPagePayloadBytes: pageRequest.maxPayloadBytes.maximum,
  maxRecordResponseBytes: schema.$defs.ConversationRecordsPageResult["x-maxEncodedBytes"],
  maxRuntimeRequestIdBytes: agreeing("runtime command request id bytes", [
    schema.$defs.AgentsRecheckRuntimesParams.properties.requestId["x-utf8MaxBytes"],
    schema.$defs.AgentsSetExecutablePathParams.properties.requestId["x-utf8MaxBytes"],
  ]),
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
  maxListedCredentials: schema.$defs.CredentialListResult.properties.credentials.maxItems,
  maxListedDirectoryGrants: schema.$defs.DirectoryGrantsResult.properties.grants.maxItems,
  maxConfiguredAgents: schema.$defs.AgentsListResult.properties.agents.maxItems,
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
  maxShareGrants: schema.$defs.ConversationSharesResult["x-maxGrants"],
  maxOfferTitleBytes: schema.$defs.ShareOfferParams.properties.title["x-utf8MaxBytes"],
  maxOfferRelayBytes: schema.$defs.ShareOfferParams.properties.relay["x-utf8MaxBytes"],
  maxOrgNameCharacters: schema.$defs.OrgLinkParams.properties.organizationName.maxLength,
  maxSharePage: sharePage,
  maxImageBytes: image.size.maximum,
  imageMimeTypes: image.mimeType.enum,
  maxMessageImages: arrayBound("attachments", "ImageAttachment", "maxItems"),
  maxMessageImageBytes: arrayBound("attachments", "ImageAttachment", "x-maxTotalBytes"),
  maxUploadBytes: schema.$defs.AttachmentBeginParams.properties.size.maximum,
  maxUploadedFileNameBytes:
    schema.$defs.UploadedFileAttachment.properties.name["x-utf8MaxBytes"],
  uploadedFileNamePattern: schema.$defs.UploadedFileAttachment.properties.name.pattern,
  maxMessageFiles: arrayBound("files", "LinkedFile", "maxItems"),
  maxFilePathBytes: linked.path["x-utf8MaxBytes"],
  filePathPattern: linked.path.pattern,
  maxBackgroundTaskIdBytes:
    schema.$defs.ConversationTool.properties.backgroundTaskId.maxLength,
  backgroundTaskIdPattern:
    schema.$defs.ConversationTool.properties.backgroundTaskId.pattern,
  conversationIdPattern: agreeing(
    "conversationId pattern",
    Object.entries(schema.$defs).flatMap(([name, def]) =>
      def.properties?.conversationId &&
      (def.properties.conversationId.pattern || !issueThreads.has(name))
        ? [def.properties.conversationId.pattern]
        : [],
    ),
  ),
  maxConversationTitleBytes: agreeing("conversation title bytes", [
    schema.$defs.ConversationSummary.properties.title["x-utf8MaxBytes"],
    schema.$defs.ConversationView.properties.title["x-utf8MaxBytes"],
  ]),
  // What a person may rename a conversation to, counted in code points.
  maxConversationRenameCharacters:
    schema.$defs.ConversationRenameParams.properties.title.maxLength,
  maxConversationPreviewBytes:
    schema.$defs.ConversationSummary.properties.preview["x-utf8MaxBytes"],
  maxSyncIdBytes: schema.$defs.RecordScope.properties.receiver["x-utf8MaxBytes"],
  decimalU64Pattern: agreeing("decimal u64 pattern", [
    pageRequest.after.pattern,
    pageRequest.target.pattern,
    schema.$defs.RecordWireRecord.properties.position.pattern,
    schema.$defs.ConversationRecordsHeadResult.properties.head.pattern,
    schema.$defs.ConversationViewCursor.properties.position.pattern,
    ...catalogueDecimalFields.map((field) => field.pattern),
  ]),
  maxDecimalU64Characters: agreeing("decimal u64 width", [
    pageRequest.after.maxLength,
    pageRequest.target.maxLength,
    schema.$defs.RecordWireRecord.properties.position.maxLength,
    schema.$defs.ConversationRecordsHeadResult.properties.head.maxLength,
    schema.$defs.ConversationViewCursor.properties.position.maxLength,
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
  maxListedConversations:
    schema.$defs.ConversationListResult.properties.conversations.maxItems,
  maxCataloguePageEntries:
    schema.$defs.ConversationObserveResult.properties.conversations.maxItems,
  maxToolStructuredContentBytes:
    schema.$defs.ConversationTool.properties.structuredContent["x-utf8MaxBytes"],
  maxToolSteps: schema.$defs.ConversationTool.properties.steps.maxItems,
  maxMcpNameBytes: agreeing("MCP server and tool name bytes", [
    schema.$defs.ConversationMcpTool.properties.server["x-utf8MaxBytes"],
    schema.$defs.ConversationMcpTool.properties.tool["x-utf8MaxBytes"],
    mcpCall.server["x-utf8MaxBytes"],
    mcpCall.tool["x-utf8MaxBytes"],
    mcpRead.server["x-utf8MaxBytes"],
    mcpMessage.server["x-utf8MaxBytes"],
    mcpContext.server["x-utf8MaxBytes"],
    messageApp.server["x-utf8MaxBytes"],
    messageApp.tool["x-utf8MaxBytes"],
  ]),
  maxUiResourceUriBytes:
    schema.$defs.ConversationMcpTool.properties.resourceUri["x-utf8MaxBytes"],
  mcpAppInstanceIdPattern: schema.$defs.McpAppReference.properties.instanceId.pattern,
  // What an app may send is what its review can show and what the view
  // carries of a call the connection saw: one bound.
  maxMcpArgumentsBytes: agreeing("app arguments and review bytes", [
    mcpCall.argumentsJson["x-utf8MaxBytes"],
    schema.$defs.ConversationMcpTool.properties.argumentsJson["x-utf8MaxBytes"],
  ]),
  maxOpenReviews: reviewLimit("MAX_OPEN_REVIEWS"),
  maxListedReviews: schema.$defs.ConversationView.properties.permissions.maxItems,
  maxReviewEntryToolNameBytes:
    schema.$defs.ConversationReviewEntry.properties.toolName["x-utf8MaxBytes"],
  maxQuestionEntryMessageBytes:
    schema.$defs.ConversationQuestionEntry.properties.message["x-utf8MaxBytes"],
  maxOpenQuestions: maxOpenQuestions,
  maxIssueTitleBytes: agreeing("issue title bytes", [
    schema.$defs.IssueCreateParams.properties.title["x-utf8MaxBytes"],
    schema.$defs.IssueUpdateParams.properties.title["x-utf8MaxBytes"],
  ]),
  maxIssueTextBytes: agreeing("issue text bytes", [
    schema.$defs.IssueCreateParams.properties.description["x-utf8MaxBytes"],
    schema.$defs.IssueUpdateParams.properties.description["x-utf8MaxBytes"],
    schema.$defs.IssueCommentParams.properties.body["x-utf8MaxBytes"],
  ]),
  maxArtifactNameBytes: agreeing("artifact name bytes", [
    schema.$defs.ArtifactCreateParams.properties.name["x-utf8MaxBytes"],
    schema.$defs.ArtifactRenameParams.properties.name["x-utf8MaxBytes"],
  ]),
  maxArtifactQuoteBytes: agreeing("artifact quote bytes", [
    schema.$defs.ArtifactAnchor.properties.quote["x-utf8MaxBytes"],
    schema.$defs.ConversationArtifactReference.properties.quote["x-utf8MaxBytes"],
  ]),
  artifactCommentTextPattern: agreeing("artifact comment text pattern", [
    schema.$defs.ArtifactCommentParams.properties.text.pattern,
    schema.$defs.ArtifactReplyParams.properties.text.pattern,
  ]),
  maxArtifactCommentTextBytes: agreeing("artifact comment text bytes", [
    schema.$defs.ArtifactCommentParams.properties.text["x-utf8MaxBytes"],
    schema.$defs.ArtifactReplyParams.properties.text["x-utf8MaxBytes"],
  ]),
  maxArtifactAnchorContextCharacters: agreeing("artifact anchor context characters", [
    schema.$defs.ArtifactAnchor.properties.prefix.maxLength,
    schema.$defs.ArtifactAnchor.properties.suffix.maxLength,
  ]),
  maxReviewInputBytes: permission.argumentsJson["x-utf8MaxBytes"],
  maxReviewOptions: permission.options.maxItems,
  maxReviewOptionLabelBytes:
    schema.$defs.ConversationPermissionOption.properties.label["x-utf8MaxBytes"],
  maxReviewToolNameBytes: permission.toolName["x-utf8MaxBytes"],
  maxReviewBytes: agreeing("review bytes", [
    schema.$defs.ConversationPermissionReviewResult.properties.totalBytes.maximum,
    schema.$defs.ConversationPermissionReviewParams.properties.offset.maximum + 1,
  ]),
  maxReviewRangeBytes: agreeing("review range bytes", [
    schema.$defs.ConversationPermissionReviewParams.properties.maxBytes.maximum,
    schema.$defs.ConversationQuestionReviewParams.properties.maxBytes.maximum,
  ]),
  maxMcpResultBytes:
    schema.$defs.McpCallToolResult.properties.resultJson["x-utf8MaxBytes"],
  // An app's message is held to what the person's own may take.
  maxMcpMessageBytes: agreeing("app message and sent message bytes", [
    mcpMessage.text["x-utf8MaxBytes"],
    schema.$defs.ConversationSendParams.properties.text["x-utf8MaxBytes"],
  ]),
  // An empty message is refused at the wire, before anything is recorded.
  minMcpMessageCharacters: mcpMessage.text.minLength,
  // The turn an app's message became is a turn like any other.
  maxExecutionIdBytes: agreeing("execution identity bytes", [
    schema.$defs.McpSendMessageResult.properties.executionId["x-utf8MaxBytes"],
    schema.$defs.ConversationMessage.properties.executionId["x-utf8MaxBytes"],
    messageApp.executionId["x-utf8MaxBytes"],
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
  mcpAppMimeType: mcpResource.mimeType.const,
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
  // The most of a review one conversation.permissionReview answers.
  "maxReviewRangeBytes",
  // The most reviews a view lists, the agent's and the apps' together.
  "maxListedReviews",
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
  rs += `/// Published bound from the product schema.\npub const ${snake(name).toUpperCase()}: usize = ${bounds[name]};\n`
}
for (const name of [
  "maxVoiceReadPathCharacters",
  "maxVoiceReadQueryCharacters",
  "maxVoiceReadOffset",
  "maxRuntimeNotes",
  "maxRuntimeNoteNames",
]) {
  rs += `pub const ${snake(name).toUpperCase()}: usize = ${bounds[name]};\n`
}
rs += `pub const RECHECKS_PER_WINDOW: usize = ${recheckBudget.perWindow};\n`
rs += `pub const REMEMBERED_RECHECKS: usize = ${recheckBudget.remembered};\n`
rs += `pub const RECHECK_WINDOW_MS: u64 = ${recheckBudget.windowMs};\n`
rs += `/// Published request-frame maximum from the product schema, in bytes.\npub const MAX_PAYLOAD_BYTES: i64 = ${maxOrdinaryResponseBytes};\n`
rs += `/// Published decimal shape from the product schema, including a view cursor position.\npub const DECIMAL_U64_PATTERN: &str = ${JSON.stringify(bounds.decimalU64Pattern)};\n`
rs += `/// Published decimal width from the product schema, in characters.\npub const MAX_DECIMAL_U64_CHARACTERS: usize = ${bounds.maxDecimalU64Characters};\n`
// An app's message past it is refused at the wire, before anything is
// recorded; and the conversation's own input bound is never larger, which the
// gateway's configuration holds to it — so it sits with the contract.
contractRs += `/// Published bound from the product schema.\npub const MAX_MCP_MESSAGE_BYTES: usize = ${bounds.maxMcpMessageBytes};\n`
for (const [name, value] of Object.entries(passiveReadTiming)) {
  rs += `/// Published passive read timing from the product schema, in milliseconds.\npub const PASSIVE_${snake(name).toUpperCase()}: u64 = ${value};\n`
}
// Pure values the gateway's own layers read (the review, the call, the read,
// the ticket), so they sit with the product contract, not the wire. The
// client's allowance and deadlines are the client's alone.
for (const name of ["reviewDeadlineMs", "callTimeoutMs", "readTimeoutMs"]) {
  contractRs += `/// Published MCP App call timing from the product schema, in milliseconds.\npub const MCP_APP_${snake(name).toUpperCase()}: u64 = ${mcpAppCallTiming[name]};\n`
}
// The gateway's own bounds for an inspection; the client's allowance and
// deadline are the client's alone.
for (const name of ["deadlineMs", "maxToolPages", "maxUiReads", "maxConcurrent"]) {
  const type = name === "deadlineMs" ? "u64" : "usize"
  contractRs += `/// Published mcpServers.inspect policy from the product schema${name === "deadlineMs" ? ", in milliseconds" : ""}.\npub const MCP_SERVER_INSPECT_${snake(name).toUpperCase()}: ${type} = ${mcpServerInspect[name]};\n`
}
contractRs += `/// Published lifetime of an MCP App's resource ticket from the product schema, in milliseconds.\npub const MCP_RESOURCE_TICKET_MS: u64 = ${bounds.mcpResourceTicketMs};\n`
ts += `${doc(
  "Passive source and delivery deadlines. The minimum request deadline is their sum and the travel time of every method; clients raise shorter configured timeouts to this floor.",
)}export const passiveReadTiming = ${JSON.stringify(passiveReadTiming)} as const\n`
ts += `${doc(
  "How long an MCP App's calls can take the gateway: a destructive tool's review waits up to reviewDeadlineMs for the person, then the call itself up to callTimeoutMs; a resource read up to readTimeoutMs; clientAllowanceMs covers audit writes, the response and scheduling. callDeadlineMs is reviewDeadlineMs + callTimeoutMs + clientAllowanceMs. callDeadlineMs is the time limit of the methods, and a client waits the travel time longer, for mcp.callTool and mcp.sendMessage, each of which can wait on a review, and for mcp.readResource and mcp.updateModelContext too, whose own steps fit within it; giving up sooner would drop an answer the gateway may still send. These bound a request to an open conversation. A closed one is opened first, the agent's launch and startup, and only then does the request's own budget, a review's among them, begin. No published deadline covers that opening, so a client that gives up then may still drop an answer the gateway sends later.",
)}export const mcpAppCallTiming = ${JSON.stringify(mcpAppCallTiming)} as const\n`
ts += `${doc(
  "How mcpServers.inspect is bounded: one inspection runs at most deadlineMs, reads at most maxToolPages pages of tools and maxUiReads UI resources, and at most maxConcurrent run at once. The method's time limit is requestDeadlineMs, the deadline plus clientAllowanceMs for stopping the server, the audit records and the response; a client waits the travel time longer.",
)}export const mcpServerInspect = ${JSON.stringify(mcpServerInspect)} as const\n`
ts += `${doc(
  "The SDK's rules for a stored MCP server, as x-mcpServerRules publishes them: at most maxServers servers, the managed one included; a name of 1 to nameMaxBytes bytes; at most maxArgs arguments of at most argMaxBytes bytes each; a variable name of 1 to environmentNameMaxBytes bytes. The gateway refuses past them (mcp_servers_invalid); a client may refuse early by reading these.",
)}export const mcpServerRules = ${JSON.stringify(mcpServerRules)} as const\n`
ts += `${doc(
  "A channel's bounds, as x-channelRules publishes them: at most maxChannels per person; a name of 1 to maxNameChars characters once trimmed; notes of at most maxNotesBytes bytes; at most maxResources files and folders of at most maxResourceBytes bytes of paths in all; each path at most maxPathBytes bytes. The gateway refuses past them (invalid_request, channel_limit_reached); a client may refuse early by reading these.",
)}export const channelRules = ${JSON.stringify(channelRules)} as const\n`
ts += `${doc(
  "Bounds the product schema puts on attachments and conversations, generated from it so no copy of a number can drift.",
)}export const bounds = ${JSON.stringify(bounds)} as const\n`
ts += `export const eventSubscriptionBounds = ${JSON.stringify({
  maxCursorCharacters: schema.$defs.ConversationEventCursor.maxLength,
  maxBatchEvents: schema.$defs.ConversationEvents.properties.events.maxItems,
  minKinds: schema.$defs.ConversationSubscribeEventsParams.properties.kinds.minItems,
  maxKinds: schema.$defs.ConversationSubscribeEventsParams.properties.kinds.maxItems,
  uniqueKinds:
    schema.$defs.ConversationSubscribeEventsParams.properties.kinds.uniqueItems,
  ...Object.fromEntries(
    ["executionId", "toolId", "name", "status", "outcome"].map((field) => [
      `max${field[0].toUpperCase()}${field.slice(1)}Characters`,
      schema.$defs.ConversationEvent.properties[field].maxLength,
    ]),
  ),
})} as const\n`
const eventKinds = schema.$defs.ConversationSubscribeEventsParams.properties.kinds
if (
  !Number.isSafeInteger(eventKinds.minItems) ||
  eventKinds.minItems < 1 ||
  !Number.isSafeInteger(eventKinds.maxItems) ||
  eventKinds.maxItems < eventKinds.minItems ||
  typeof eventKinds.uniqueItems !== "boolean"
)
  throw new Error("Invalid event subscription filter bounds")
const eventOptions = schema.$defs.ConversationSubscribeEventsParams
function nonNullOptionalFields(definition) {
  return Object.entries(definition.properties).flatMap(([name, node]) => {
    if (definition.required.includes(name)) return []
    const owner = node.$ref ? schema.$defs[node.$ref.split("/").at(-1)] : node
    return owner.type === "null" ||
      (Array.isArray(owner.type) && owner.type.includes("null"))
      ? []
      : [name]
  })
}
const nonNullEventOptions = nonNullOptionalFields(eventOptions)
rs += `/// Event filter bounds published by the product schema.\npub const MIN_EVENT_SUBSCRIPTION_KINDS: usize = ${eventKinds.minItems};\npub const MAX_EVENT_SUBSCRIPTION_KINDS: usize = ${eventKinds.maxItems};\npub const UNIQUE_EVENT_SUBSCRIPTION_KINDS: bool = ${eventKinds.uniqueItems};\n`
rs += `/// Optional event subscription fields whose published schema forbids explicit null.\npub const NON_NULL_EVENT_SUBSCRIPTION_OPTIONS: &[&str] = &${JSON.stringify(nonNullEventOptions)};\n`
ts += `/** Kind/metadata relationships derived from ConversationEvent's JSON Schema conditionals. */\nexport const conversationEventMetadataRules = ${JSON.stringify(eventMetadataRules(schema))} as const\n`
for (const [kind, entries] of [
  ["Method", productMethods],
  ["Event", manifest.events],
]) {
  const key = (name) =>
    name
      .split(".")
      .map((part) => part[0].toUpperCase() + part.slice(1))
      .join("")
  rs += `pub mod product_${kind.toLowerCase()} { ${Object.keys(entries)
    .map(
      (name) =>
        `pub const ${snake(key(name)).replace(/^_/, "").toUpperCase()}: &str = ${JSON.stringify(name)};`,
    )
    .join("\n")} }\n`
  ts += `export const Product${kind} = ${JSON.stringify(Object.fromEntries(Object.keys(entries).map((name) => [key(name), name])))} as const\n`
}
rs += rustWireShapes(schema.$defs, [
  "SessionChallenge",
  "SessionAuthenticateParams",
  "ProductSessionReady",
])
rs += `pub const PRODUCT_HANDSHAKE_METHOD: &str = ${JSON.stringify(manifest.handshakeMethod)};
pub const PRODUCT_READY_METHODS: &[&str] = &[${readyMethods.map(JSON.stringify).join(",")}];
`
rs += actionForMethodRust()
rs += methodEnumRust(productMethods, facts)
rs += appRightConversionsRust(rights)
ts += appRightsIncludedTs(rights)
ts += permissionsTs(work, phone)
ts += `export const ProductHandshakeMethod = ${JSON.stringify(manifest.handshakeMethod)} as const
export const productReadyMethods = ${JSON.stringify(readyMethods)} as const
`
ts += `${doc(
  "The grant each product method asks Cedar for, generated from protocol/product/manifest.json. null means another owner admits the method: the handshake or auth.session. What a person works with has a permission for each thing, such as sessions.change or issues.read; reading a chat's records or catalogue asks for conversation.read; running a configured server, or enrolling a device, asks for credential.manage.",
)}export const productMethodGrants = ${JSON.stringify(methodGrants(productMethods))} as const\n`
rs += `pub const PRODUCT_VERSION: u64 = ${manifest.version};\npub const PRODUCT_SESSION_PATH: &str = ${JSON.stringify(manifest.path)};\n`
const productAnswerShapes = answerShapes(schema.$defs, productMethods, manifest.events)
const answerShapesTs = await format(answerShapesTypescript(productAnswerShapes), {
  ...(await resolveConfig(resolve(root, "prettier.config.js"))),
  parser: "typescript",
})
ts = await format(ts, {
  ...(await resolveConfig(resolve(root, "prettier.config.js"))),
  parser: "typescript",
})
let imports = ""
const rustImports = new Map()
for (const externalType of externalRustTypes) {
  const separator = externalType.lastIndexOf("::")
  const module = externalType.slice(0, separator)
  const name = externalType.slice(separator + 2)
  const names = rustImports.get(module) ?? []
  names.push(name)
  rustImports.set(module, names)
}
for (const [module, names] of rustImports) {
  imports += `use ${module}::{${names.sort().join(", ")}};\n`
}
rs = rs.replace("__EXTERNAL_RUST_IMPORTS__", imports)
rs = rs.replace(
  "__SHARED_RUST_IMPORTS__",
  sharedRustReferences.size
    ? `use crate::product_contract::generated::{${[...sharedRustReferences].sort().join(",")}};\n`
    : "",
)
const formatted = spawnSync("rustfmt", ["--edition", "2021"], {
  input: rs,
  encoding: "utf8",
})
if (formatted.status !== 0) throw new Error(formatted.stderr)
const formattedMethods = spawnSync("rustfmt", ["--edition", "2021"], {
  input: rustMethodTypes({
    methods: productMethods,
    facts,
    defs: schema.$defs,
    sharedEnums: sharedOutcomes,
    errorDetails,
    externalTypes: Object.fromEntries(
      Object.entries(schema.$defs).flatMap(([name, def]) =>
        def["x-rust-type"] ? [[name, def["x-rust-type"]]] : [],
      ),
    ),
  }),
  encoding: "utf8",
})
if (formattedMethods.status !== 0) throw new Error(formattedMethods.stderr)
const formattedValues = spawnSync("rustfmt", ["--edition", "2021"], {
  input: rustValues(sharedErrors, productLanes, errorFields, timeLimits.common),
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
  input: permissionsRust(work, phone),
  encoding: "utf8",
})
if (formattedPermissions.status !== 0) throw new Error(formattedPermissions.stderr)
const formattedContract = spawnSync("rustfmt", ["--edition", "2021"], {
  input: contractRs,
  encoding: "utf8",
})
if (formattedContract.status !== 0) throw new Error(formattedContract.stderr)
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
  [productOutputs.rust, formatted.stdout],
  [productOutputs.rustMethods, formattedMethods.stdout],
  [productOutputs.rustValues, formattedValues.stdout],
  [productOutputs.appRights, formattedRights.stdout],
  [productOutputs.permissions, formattedPermissions.stdout],
  [productOutputs.rustContract, formattedContract.stdout],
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

/**
 * Each product method as the manifest declares it: the params schema name,
 * or null, the grant Cedar is asked for, or null when another owner admits
 * the method, and the admission lane it waits in. A missing grant or lane is
 * a refusal, not a default.
 *
 * @param {unknown} methods
 * @returns {Record<string, { params: string | null, grant: string | null, lane: string, result: string | string[] | null, guest: boolean }>}
 */
function methodCatalog(methods) {
  if (!methods || typeof methods !== "object" || Array.isArray(methods))
    throw new Error("Product manifest methods must be an object")
  /** @type {Record<string, { params: string | null, grant: string | null, lane: string, result: string | string[] | null, guest: boolean }>} */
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
        key !== "right"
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
    // What the method answers with is declared, never inferred: null says no
    // schema definition describes the answer, and the client checks it by hand.
    if (!Object.hasOwn(spec, "result"))
      throw new Error(`Product method ${method} must declare its result`)
    const params = spec.params
    const grant = spec.grant
    if (params !== null && typeof params !== "string")
      throw new Error(`Product method ${method} params must name a schema or be null`)
    if (grant !== null && (typeof grant !== "string" || grant.length === 0))
      throw new Error(`Product method ${method} has no declared grant`)
    const follows =
      Object.hasOwn(schema.$defs[spec.params]?.properties ?? {}, "followId") &&
      method !== "follows.stop"
    if (Object.hasOwn(spec, "change") !== follows)
      throw new Error(
        `Product method ${method}: a follow, and only one, names its change`,
      )
    if (Object.hasOwn(spec, "change") && typeof spec.change !== "string")
      throw new Error(`Product method ${method} change must name a schema`)
    if (Object.hasOwn(spec, "guest") && spec.guest !== true)
      throw new Error(`Product method ${method} guest must be true or absent`)
    catalog[method] = {
      params,
      grant,
      lane: spec.lane,
      result: spec.result,
      ...(Object.hasOwn(spec, "change") ? { change: spec.change } : {}),
      guest: spec.guest === true,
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

/** The grant lookup by wire name, over the generated [`ProductMethod`]. */
function actionForMethodRust() {
  return `/// The grant Cedar is asked for before this method is dispatched.
pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}
`
}

/**
 * The manifest's methods as one closed Rust type, so the gateway routes by an
 * exhaustive match rather than by strings: a manifest method with no route is
 * a compile error. Each variant knows its wire name, its grant and its lane,
 * and [`ProductParams`] decodes each method's params into its declared type.
 *
 * @param {Record<string, { params: string | null, grant: string | null, lane: string, guest: boolean }>} methods
 */
function methodEnumRust(methods, facts) {
  const entries = Object.entries(methods)
  const variants = entries.map(([method]) => methodTypeName(method))
  if (new Set(variants).size !== variants.length)
    throw new Error("Two product methods share one Rust variant name")
  return `/// A method \`protocol/product/manifest.json\` declares.
///
/// Generated: the manifest is the only list of methods, and this enum is
/// how the gateway names one once a frame is read. A method with no route
/// in an exhaustive match does not compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    ${entries.map(([method]) => `${methodTypeName(method)},`).join("\n    ")}
}

impl ProductMethod {
    /// Every method, in manifest order.
    pub const ALL: &'static [ProductMethod] = &[${variants.map((variant) => `ProductMethod::${variant}`).join(", ")}];

    /// The method a frame names, or \`None\` when the manifest has none by
    /// that name.
    pub fn parse(method: &str) -> Option<Self> {
        match method {
            ${entries.map(([method]) => `${JSON.stringify(method)} => Some(ProductMethod::${methodTypeName(method)}),`).join("\n            ")}
            _ => None,
        }
    }

    /// The method's wire name.
    pub const fn as_str(self) -> &'static str {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${JSON.stringify(method)},`).join("\n            ")}
        }
    }

    /// The grant Cedar is asked for; \`None\` when another owner admits the
    /// method (see [\`action_for_method\`]).
    pub const fn grant(self) -> Option<&'static str> {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.grant === null ? "None" : `Some(${JSON.stringify(spec.grant)})`},`).join("\n            ")}
        }
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${methodRightRust(rights.methods[method])},`).join("\n            ")}
        }
    }

    /// Whether a guest session may call the method (manifest \`guest: true\`):
    /// a teammate from another gateway, who reaches work here only through
    /// a share, so the work's own admission still decides each call.
    pub const fn guest(self) -> bool {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.guest},`).join("\n            ")}
        }
    }

    pub const fn changes(self) -> bool {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${facts[method].changes},`).join("\n            ")}
        }
    }

    /// The admission lane the method waits in.
    pub const fn lane(self) -> ProductLane {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ProductLane::${methodTypeName(spec.lane)},`).join("\n            ")}
        }
    }

    pub const fn answered_within(self) -> TimeLimit {
        match self {
            ${entries
              .filter(([method]) => facts[method].answeredWithin !== undefined)
              .map(
                ([method]) =>
                  `ProductMethod::${methodTypeName(method)} => ${rustTimeLimit(facts[method].answeredWithin)},`,
              )
              .join("\n            ")}
            _ => TimeLimit::Ordinary,
        }
    }

    /// The schema definitions a successful answer is one of, as the manifest
    /// declares them; \`None\` when no definition describes the answer.
    pub const fn result_schemas(self) -> Option<&'static [&'static str]> {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.result === null ? "None" : `Some(&[${(typeof spec.result === "string" ? [spec.result] : spec.result).map((name) => JSON.stringify(name)).join(", ")}])`},`).join("\n            ")}
        }
    }

    /// Decode \`params\` into this method's declared params type. A method
    /// whose manifest params are \`null\` takes an empty object.
    pub fn decode_params(self, params: Value) -> Result<ProductParams, ParamsRefused> {
        Ok(match self {
            ${entries
              .map(([method, spec]) =>
                spec.params === null
                  ? `ProductMethod::${methodTypeName(method)} => {
                decode::<methods::${methodTypeName(method)}>(params)?;
                ProductParams::${methodTypeName(method)}
            }`
                  : `ProductMethod::${methodTypeName(method)} => ProductParams::${methodTypeName(method)}(
                decode::<methods::${methodTypeName(method)}>(params)?,
            ),`,
              )
              .join("\n            ")}
        })
    }
}

fn decode<M: Method>(params: Value) -> Result<M::Params, ParamsRefused> {
    serde_json::from_value(params).map_err(|_| ParamsRefused)
}

/// Params that do not decode into their method's declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamsRefused;

/// A method's params, decoded into the type the manifest declares for it.
pub enum ProductParams {
    ${entries
      .map(([method, spec]) =>
        spec.params === null
          ? `${methodTypeName(method)},`
          : `${methodTypeName(method)}(${spec.params}),`,
      )
      .join("\n    ")}
}

impl ProductParams {
    /// The method these params belong to.
    pub const fn method(&self) -> ProductMethod {
        match self {
            ${entries
              .map(([method, spec]) =>
                spec.params === null
                  ? `ProductParams::${methodTypeName(method)} => ProductMethod::${methodTypeName(method)},`
                  : `ProductParams::${methodTypeName(method)}(_) => ProductMethod::${methodTypeName(method)},`,
              )
              .join("\n            ")}
        }
    }
}
`
}
