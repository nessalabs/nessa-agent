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

const annotations = new Set([
  "description",
  "contentEncoding",
  "x-maxEncodedBytes",
  "x-jsonMaxBytes",
  "x-maxTotalBytes",
  "x-maxGrants",
  "x-maxDepth",
  "x-pageBytes",
  "x-default",
  "x-whole",
  "x-continues",
  "x-pairing-byte-array",
  "x-pairing-manual-code",
  "x-close-policy",
  "x-refuses-null",
  "x-keeps-null",
  "x-core-utf8-bound",
  "x-core-max-items-bound",
  "x-core-maximum-bound",
  "x-core-base64-bound",
  "tsType",
])

export const namedByClient = [
  "CloudLimitDetails",
  "SessionPermission",
  "SessionQuestion",
  "SessionSelectionErrorDetails",
  "McpRemoteErrorDetails",
  "McpServersAuditUnavailableDetails",
  "McpServersConfigTooLargeDetails",
  "McpServersInvalidDetails",
  "McpServersRevisionConflictDetails",
  "McpServersStorageUnavailableDetails",
  "NotAllowedDetails",
  "PublishingPausedDetails",
]

export const shapesReadEarly = [
  "CopiesFindParams.artifactIds",
  "InvitesCreateParams.displayName",
  "InvitesCreateParams.email",
  "LocalPageHeader.name",
  "LocalPageHeader.value",
  "LocalPagesRequestParams.body",
  "LocalPagesRequestParams.headers",
  "LocalPagesRequestParams.path",
  "PageFirst.name",
  "OwnerAsk.askId",
  "OwnerDecisionOutcome.reason",
  "OwnerDecisionOutcome.text",
  "Project.projectId",
  "SessionExpectedSelection",
  "SessionViewPress",
]

const types = new Set(["object", "array", "string", "integer", "boolean", "null"])
const subschemaLists = new Set(["allOf", "anyOf", "oneOf"])
const subschemas = new Set(["items", "not", "if", "then", "else"])

function refuse(where, detail) {
  throw new Error(`Answer shape ${where}: ${detail}`)
}

function names(method, value) {
  const list = typeof value === "string" ? [value] : value
  if (
    !Array.isArray(list) ||
    list.length === 0 ||
    list.some((name) => typeof name !== "string" || name.length === 0) ||
    new Set(list).size !== list.length
  )
    refuse(method, "result must name a schema or a list of schemas")
  return list
}

function withoutNames(node, shapes) {
  if (Array.isArray(node)) return node.map((child) => withoutNames(child, shapes))
  if (node === null || typeof node !== "object") return node
  const { $ref, ...own } = node
  const named = $ref === undefined ? {} : withoutNames(shapes[$ref], shapes)
  for (const key of Object.keys(own))
    if (Object.hasOwn(named, key))
      refuse($ref, `${key} is said here and where it is named`)
  return {
    ...named,
    ...Object.fromEntries(
      Object.entries(own).map(([key, value]) => [key, withoutNames(value, shapes)]),
    ),
  }
}

function earlyShapes(shapes, early) {
  return Object.fromEntries(
    early.map((named) => {
      const [name, field] = named.split(".")
      const shape = Object.hasOwn(shapes, name) ? shapes[name] : undefined
      const node = field === undefined ? shape : shape?.properties?.[field]
      if (node === undefined) refuse(named, "the schema does not have it")
      return [named, withoutNames(node, shapes)]
    }),
  )
}

export function answerShapes(
  definitions,
  methods,
  events,
  named = namedByClient,
  early = [],
) {
  const methodResults = {}
  for (const [method, spec] of Object.entries(methods))
    methodResults[method] = names(method, spec.result)
  const methodChanges = Object.fromEntries(
    Object.entries(methods).flatMap(([method, spec]) =>
      spec.change ? [[method, spec.change]] : [],
    ),
  )
  const eventPayloads = {}
  for (const [event, payload] of Object.entries(events))
    eventPayloads[event] = names(event, payload)
  const shapes = {}
  const pending = [
    ...Object.keys(definitions),
    ...Object.values(methods).flatMap((spec) => (spec.params ? [spec.params] : [])),
    ...Object.values(methodResults).flatMap((list) => list ?? []),
    ...Object.values(eventPayloads).flatMap((list) => list ?? []),
    ...Object.values(methodChanges),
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
        kept[key] = list.length === 1 ? list[0] : list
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
    [
      ...Object.values(methodResults),
      ...Object.values(eventPayloads),
      ...Object.values(methodChanges),
    ].flatMap((list) => list ?? []),
  )
  for (const name of named) {
    if (!Object.hasOwn(shapes, name)) refuse(name, "unknown schema")
    if (reached.has(name)) refuse(name, "an answer or event already leads to it")
  }
  reach(named)
  return {
    methodResults,
    methodChanges,
    eventPayloads,
    early: earlyShapes(shapes, early),
    shapes: Object.fromEntries([...reached].sort().map((name) => [name, shapes[name]])),
  }
}
