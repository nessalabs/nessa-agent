import { maskRustNonCode } from "./rust-boundaries.mjs"

export const AREA_HANDLERS = "scripts/architecture/area-handlers.json"
export const AREAS = "crates/nessa-gateway/src/product/areas.rs"

const NON_AREA_FN =
  /\bfn\s+answered_by_an_area\s*\([^)]*\)\s*->\s*bool\s*\{\s*!matches!\s*\(\s*method\s*,([^)]*)\)/g
const HANDLER = /\bHandle\s*<\s*(?:::\s*)?(?:\w+\s*::\s*)*(\$?\w+)\s*,?\s*>\s*for\b/g
const TABLE = /\banswers!\s*\{\s*\w+\s*\{([^{}]*)\}/g
const TABLE_RULES = /\bmacro_rules!\s*answers\s*(?=\{)/
const REGISTERED = /\bon(?:_within)?\s*::\s*<\s*(?:::\s*)?(?:\w+\s*::\s*)*(\$?\w+)/g

function nonAreaMethods(source) {
  const lists = [...maskRustNonCode(source).matchAll(NON_AREA_FN)]
  if (lists.length !== 1) return null
  const names = [...lists[0][1].matchAll(/\bProductMethod::(\w+)\b/g)].map(
    ([, name]) => name,
  )
  return names.length > 0 ? new Set(names) : null
}

function withoutTableRules(source) {
  const rules = TABLE_RULES.exec(source)
  if (!rules) return source
  const start = rules.index + rules[0].length
  let depth = 0
  let end = start
  do {
    if (source[end] === "{") depth += 1
    if (source[end] === "}") depth -= 1
    end += 1
  } while (depth > 0 && end < source.length)
  return source.slice(0, rules.index) + source.slice(end)
}

function handledMethods(sources, areaCrates) {
  const handled = new Map()
  for (const [file, source] of sources) {
    if (!areaCrates.some((crate) => file.startsWith(`${crate}/src/`))) continue
    const masked = withoutTableRules(maskRustNonCode(source))
    for (const [, table] of masked.matchAll(TABLE))
      for (const [, method] of table.matchAll(/(\w+)\s*=>/g))
        if (!handled.has(method)) handled.set(method, file)
    for (const pattern of [HANDLER, REGISTERED])
      for (const [, method] of masked.matchAll(pattern))
        if (!handled.has(method)) handled.set(method, file)
  }
  return handled
}

export function areaHandlerFailures(sources, areaCrates, waiting, pieces, base) {
  const nonArea = nonAreaMethods(sources.get(AREAS) ?? "")
  if (nonArea === null)
    return [
      `${AREAS}: no one list of non-area methods in "answered_by_an_area", so no handler can be compared with it`,
    ]
  const handled = handledMethods(sources, areaCrates)
  const failures = []
  for (const [method, file] of handled) {
    if (method.startsWith("$"))
      failures.push(
        `${file}: ${method} has a handler here written by a macro, whose method name can't be read`,
      )
    else if (nonArea.has(method) && !Object.hasOwn(waiting, method))
      failures.push(
        `${file}: ${method} has a handler here, but the gateway still answers it outside Areas in ${AREAS}. Take it out of "answered_by_an_area" and delete the old handler in the same change`,
      )
  }
  for (const [method, piece] of Object.entries(waiting)) {
    if (!handled.has(method) || !nonArea.has(method))
      failures.push(`${AREA_HANDLERS}: ${method} is connected or gone; take it off`)
    if (!pieces.includes(piece))
      failures.push(
        `${AREA_HANDLERS}: ${method} must name the piece that connects it, one of "pieces" in crate-layers.json`,
      )
    if (base && !Object.hasOwn(base, method))
      failures.push(
        `${AREA_HANDLERS}: ${method} was added to the list, which only shrinks. Connect the handler and delete the old one in the same change`,
      )
  }
  return failures
}
