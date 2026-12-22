/**
 * The shapes a client checks every gateway answer and event against, taken
 * from the product schema and the manifest. The schema is the one authority
 * for what an answer holds; the client keeps no second list of its keys.
 */

/** Every keyword the client's checker reads. A schema keyword outside this list and outside `annotations` is refused, so a new keyword cannot reach the client unchecked. */
export const shapeKeywords = [
  "$ref",
  "type",
  "const",
  "enum",
  "properties",
  "required",
  "additionalProperties",
  "items",
  "minItems",
  "maxItems",
  "uniqueItems",
  "minLength",
  "maxLength",
  "pattern",
  "x-utf8MaxBytes",
  "minimum",
  "maximum",
  "allOf",
  "anyOf",
  "oneOf",
  "not",
  "if",
  "then",
  "else",
]

/** Keywords that describe rather than constrain, or that a client validator checks itself. They are left out of the client's table. */
const annotations = new Set([
  "description",
  "contentEncoding",
  "x-maxEncodedBytes",
  "x-maxTotalBytes",
  "x-maxGrants",
  "x-pageBytes",
  "x-default",
  "x-rust-type",
  "x-whole",
  "x-continues",
  "x-pairing-byte-array",
  "x-pairing-manual-code",
  "x-close-policy",
  "x-core-utf8-bound",
  "x-core-max-items-bound",
  "x-core-maximum-bound",
  "x-core-base64-bound",
])

/**
 * Definitions the client reads by name though no answer or event leads to
 * them: what it checks before it sends, the bounds it shows, and the details
 * of a refusal. Every page loads the table before it runs, so nothing else is
 * in it. Naming a definition here that an answer already reaches is refused.
 */
export const namedByClient = [
  "ConversationCatalogueHeadParams",
  "ConversationCatalogueManifestParams",
  "ConversationCatalogueResolveParams",
  "ConversationExpectedSelection",
  "ConversationPermission",
  "ConversationQuestion",
  "ConversationReadAttachmentParams",
  "ConversationReadTranscriptParams",
  "ConversationSearchTranscriptParams",
  "ConversationSelectionErrorDetails",
  "CopiesFindParams",
  "DecisionExplainParams",
  "DecisionForgetNoteParams",
  "DecisionHelperQueueParams",
  "DecisionHelperSettingsParams",
  "DecisionLogParams",
  "DecisionOverviewParams",
  "DecisionSetHelperParams",
  "DecisionShowAnywayParams",
  "McpRemoteErrorDetails",
  "McpServersAuditUnavailableDetails",
  "McpServersConfigTooLargeDetails",
  "McpServersInvalidDetails",
  "McpServersRevisionConflictDetails",
  "McpServersStorageUnavailableDetails",
  "PageFirst",
  "PersonInviteParams",
  "ProjectRulesParams",
  "RuleChangeParams",
]

const types = new Set(["object", "array", "string", "integer", "boolean", "null"])
const subschemaLists = new Set(["allOf", "anyOf", "oneOf"])
const subschemas = new Set(["items", "not", "if", "then", "else"])

function refuse(where, detail) {
  throw new Error(`Answer shape ${where}: ${detail}`)
}

function names(method, value) {
  if (value === null) return null
  const list = typeof value === "string" ? [value] : value
  if (
    !Array.isArray(list) ||
    list.length === 0 ||
    list.some((name) => typeof name !== "string" || name.length === 0) ||
    new Set(list).size !== list.length
  )
    refuse(method, "result must name a schema, a list of schemas, or be null")
  return list
}

/**
 * The method results and event payloads the manifest names, and the schema
 * definitions they lead to, or `named` leads to, with annotations left out.
 * Every definition is still read, so an unsupported one is refused wherever
 * it is.
 *
 * @param {Record<string, unknown>} definitions
 * @param {Record<string, { params: string | null, result: unknown }>} methods
 * @param {Record<string, string>} events
 * @param {readonly string[]} named
 */
export function answerShapes(definitions, methods, events, named = namedByClient) {
  const methodResults = {}
  for (const [method, spec] of Object.entries(methods))
    methodResults[method] = names(method, spec.result)
  const eventPayloads = {}
  for (const [event, payload] of Object.entries(events))
    eventPayloads[event] = names(event, payload)
  const shapes = {}
  const pending = [
    ...Object.keys(definitions),
    ...Object.values(methods).flatMap((spec) => (spec.params ? [spec.params] : [])),
    ...Object.values(methodResults).flatMap((list) => list ?? []),
    ...Object.values(eventPayloads).flatMap((list) => list ?? []),
  ]
  const references = {}
  const reference = (from, where, name) => {
    if (!Object.hasOwn(definitions, name)) refuse(where, `unknown schema ${name}`)
    references[from].push(name)
    pending.push(name)
  }
  function strip(from, where, node) {
    if (node === null || typeof node !== "object" || Array.isArray(node))
      refuse(where, "a schema must be an object")
    const kept = {}
    for (const [key, value] of Object.entries(node)) {
      if (annotations.has(key)) continue
      if (!shapeKeywords.includes(key)) refuse(where, `unsupported keyword ${key}`)
      if (key === "$ref") {
        if (typeof value !== "string" || !value.startsWith("#/$defs/"))
          refuse(where, "only local references are supported")
        reference(from, where, value.slice("#/$defs/".length))
        kept[key] = value.slice("#/$defs/".length)
      } else if (key === "properties") {
        if (value === null || typeof value !== "object" || Array.isArray(value))
          refuse(where, "properties must be an object")
        kept[key] = Object.fromEntries(
          Object.entries(value).map(([name, child]) => [
            name,
            strip(from, `${where}.${name}`, child),
          ]),
        )
      } else if (subschemaLists.has(key)) {
        if (!Array.isArray(value) || value.length === 0)
          refuse(where, `${key} must be a list of schemas`)
        kept[key] = value.map((child, index) =>
          strip(from, `${where}/${key}/${index}`, child),
        )
      } else if (subschemas.has(key)) {
        kept[key] = strip(from, `${where}/${key}`, value)
      } else if (key === "type") {
        const list = Array.isArray(value) ? value : [value]
        if (list.length === 0 || list.some((type) => !types.has(type)))
          refuse(where, `unsupported type ${JSON.stringify(value)}`)
        kept[key] = list
      } else if (key === "additionalProperties") {
        if (value !== false) refuse(where, "additionalProperties must be false")
        kept[key] = value
      } else if (key === "pattern") {
        try {
          new RegExp(value, "u")
        } catch {
          refuse(where, `pattern ${value} is not an ECMAScript pattern`)
        }
        kept[key] = value
      } else {
        kept[key] = value
      }
    }
    return kept
  }
  while (pending.length) {
    const name = pending.pop()
    if (Object.hasOwn(shapes, name)) continue
    if (!Object.hasOwn(definitions, name)) refuse(name, "unknown schema")
    references[name] = []
    shapes[name] = null
    shapes[name] = strip(name, name, definitions[name])
  }
  const reached = new Set()
  const reach = (from) => {
    const next = [...from]
    while (next.length) {
      const name = next.pop()
      if (reached.has(name)) continue
      reached.add(name)
      next.push(...references[name])
    }
  }
  reach(
    [...Object.values(methodResults), ...Object.values(eventPayloads)].flatMap(
      (list) => list ?? [],
    ),
  )
  for (const name of named) {
    if (!Object.hasOwn(shapes, name)) refuse(name, "unknown schema")
    if (reached.has(name)) refuse(name, "an answer or event already leads to it")
  }
  reach(named)
  return {
    methodResults,
    eventPayloads,
    shapes: Object.fromEntries([...reached].sort().map((name) => [name, shapes[name]])),
  }
}

/** The client's generated module: the tables above, as data. */
export function answerShapesTypescript({ methodResults, eventPayloads, shapes }) {
  return `/* eslint-disable */
/* Generated from protocol/product/v1.json and manifest.json. Do not edit. */
/** The name of a schema definition in productShapeSources. */
export type ProductShapeName = ${Object.keys(shapes)
    .map((name) => JSON.stringify(name))
    .join(" | ")}
/** A keyword the client's answer checker reads (protocol/product-shape.ts). */
export type ProductShapeKeyword = ${shapeKeywords.map((keyword) => JSON.stringify(keyword)).join(" | ")}
/** The schema definitions each product method answers with, or null when no definition describes its answer. */
export const productMethodResults: Readonly<Record<string, readonly string[] | null>> = ${JSON.stringify(methodResults)}
/** The schema definition each product event carries. */
export const productEventPayloads: Readonly<Record<string, readonly string[] | null>> = ${JSON.stringify(eventPayloads)}
/** The schema definitions an answer or event leads to, and those the client reads by name (namedByClient in scripts/product-protocol/answer-shapes.mjs), as JSON text, annotations left out; references name a definition. Parsed on first use (protocol/product-shape.ts). */
export const productShapeSources: Readonly<Record<ProductShapeName, string>> = {
${Object.entries(shapes)
  .map(
    ([name, shape]) =>
      `  ${JSON.stringify(name)}: ${JSON.stringify(JSON.stringify(shape))},`,
  )
  .join("\n")}
}
/** One schema node of a definition in productShapeSources. */
export type ProductShapeNode = {
  readonly $ref?: string
  readonly type?: readonly ("object" | "array" | "string" | "integer" | "boolean" | "null")[]
  readonly const?: unknown
  readonly enum?: readonly unknown[]
  readonly properties?: Readonly<Record<string, ProductShapeNode>>
  readonly required?: readonly string[]
  readonly additionalProperties?: false
  readonly items?: ProductShapeNode
  readonly minItems?: number
  readonly maxItems?: number
  readonly uniqueItems?: boolean
  readonly minLength?: number
  readonly maxLength?: number
  readonly pattern?: string
  readonly "x-utf8MaxBytes"?: number
  readonly minimum?: number
  readonly maximum?: number
  readonly allOf?: readonly ProductShapeNode[]
  readonly anyOf?: readonly ProductShapeNode[]
  readonly oneOf?: readonly ProductShapeNode[]
  readonly not?: ProductShapeNode
  readonly if?: ProductShapeNode
  readonly then?: ProductShapeNode
  readonly else?: ProductShapeNode
}
`
}
