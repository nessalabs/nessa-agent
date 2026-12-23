import { posix } from "node:path"
import { hasTestCfg, testOnlyCfg } from "./policy-engine.mjs"
import { maskRustNonCode } from "./rust-boundaries.mjs"

export const CRATE_INCLUDES = "scripts/architecture/crate-includes.json"

const LITERAL = /r?#*"([^"]*)"#*/g

const includeKey = ({ from, to }) => `${from} -> ${to}`

const crateOf = (path, crates) =>
  crates.find((directory) => path.startsWith(`${directory}/`)) ?? null

const literals = (text) => [...text.matchAll(LITERAL)].map((match) => match[1])

function closing(masked, open) {
  const pairs = { "[": "]", "(": ")", "{": "}" }
  const end = pairs[masked[open]]
  let depth = 0
  for (let at = open; at < masked.length; at += 1) {
    if (masked[at] === masked[open]) depth += 1
    if (masked[at] === end && (depth -= 1) === 0) return at + 1
  }
  return masked.length
}

function attributeRuns(masked) {
  const runs = []
  const start = /#\[/g
  for (let match; (match = start.exec(masked));) {
    const attributes = []
    let at = match.index
    while (masked.startsWith("#[", at)) {
      const end = closing(masked, at + 1)
      attributes.push([at, end])
      start.lastIndex = end
      at = end
      while (/\s/.test(masked[at] ?? "")) at += 1
    }
    const body = at + masked.slice(at).search(/[{;]/)
    const itemEnd = masked[body] === "{" ? closing(masked, body) : body
    const test = hasTestCfg(masked.slice(match.index, start.lastIndex))
    runs.push({ attributes, start: match.index, itemEnd, test })
  }
  return runs
}

function inlineModules(masked) {
  return [...masked.matchAll(/\bmod\s+(\w+)\s*\{/g)].map((match) => {
    const open = match.index + match[0].length - 1
    return { name: match[1], open, end: closing(masked, open) }
  })
}

function pathOf(masked, source, [start, end]) {
  const code = masked.slice(start, end)
  const name = /^#\[\s*(?:path|cfg_attr\s*\([\s\S]*\bpath)\s*=/.exec(code)
  if (name === null) return null
  const [target] = literals(source.slice(start + name[0].length, end))
  const condition = /^#\[\s*cfg_attr\s*\(([\s\S]*?),\s*path\s*=$/.exec(name[0])
  return { target, test: condition !== null && testOnlyCfg(condition[1]) }
}

function includesOf(from, source, crate) {
  if (!/\bpath\s*=|\binclude!/.test(source)) return []
  const masked = maskRustNonCode(source)
  const runs = attributeRuns(masked)
  const modules = inlineModules(masked)
  const folder = posix.dirname(from)
  const wholeFile = /^\s*#!\[\s*cfg\s*\(\s*test\s*\)\s*\]/m.test(masked)
  const tested = (at) =>
    wholeFile || runs.some((run) => run.test && run.start <= at && at <= run.itemEnd)
  const found = []
  for (const run of runs)
    for (const attribute of run.attributes) {
      const path = pathOf(masked, source, attribute)
      if (path?.target === undefined) continue
      const inside = modules
        .filter((module) => module.open < attribute[0] && attribute[0] < module.end)
        .map((module) => module.name)
      const folders = inside.length
        ? [folder, posix.join(folder, posix.basename(from, ".rs"))]
        : [folder]
      found.push({
        places: folders.map((base) => posix.join(base, ...inside, path.target)),
        test: path.test || tested(attribute[0]),
      })
    }
  for (const match of masked.matchAll(/\binclude!\s*[([{]/g)) {
    const open = match.index + match[0].length - 1
    const [first, ...rest] = literals(source.slice(open, closing(masked, open)))
    if (first === undefined || first === "OUT_DIR") continue
    const place =
      first === "CARGO_MANIFEST_DIR"
        ? posix.join(crate, rest.join(""))
        : posix.join(folder, [first, ...rest].join(""))
    found.push({ places: [place], test: tested(match.index) })
  }
  return found
}

export function crateIncludes(sources, crates) {
  const found = []
  const known = new Map(sources)
  for (const [from, source] of sources) {
    const crate = crateOf(from, crates)
    if (crate === null) continue
    const tested = /^\/(?:tests|benches)\//.test(from.slice(crate.length))
    for (const { places, test } of includesOf(from, source, crate)) {
      const to = places.find((place) => known.has(place)) ?? places[0]
      const other = crateOf(to, crates)
      if (other === null || other === crate) continue
      found.push({ from, to, testOnly: tested || test })
    }
  }
  return found
}

function groupItems(text, open) {
  const names = []
  let depth = 0
  let item = ""
  for (const char of text.slice(open + 1, closing(text, open) - 1)) {
    if (char === "{") depth += 1
    if (char === "}") depth -= 1
    if (char === "," && depth === 0) {
      names.push(item)
      item = ""
    } else item += char
  }
  return [...names, item].map((name) => /^\s*(\*|\w*)/.exec(name)[1])
}

function names(source, modules) {
  if (!source.includes("crate")) return false
  const text = maskRustNonCode(source)
  for (const match of text.matchAll(/\bcrate\s*::\s*(?:(\w+|\*)|\{)/g)) {
    const used = match[1]
      ? [match[1]]
      : groupItems(text, match.index + match[0].length - 1)
    if (used.some((name) => name === "*" || modules.includes(name))) return true
  }
  return false
}

export function filesThatUse(sources, { from, modules }, crates) {
  const crate = crateOf(from, crates)
  return [...sources].filter(
    ([path, text]) => crateOf(path, crates) === crate && names(text, modules),
  ).length
}

function countedBefore(entry, listed, crates, base) {
  const counted = (base?.includes ?? []).filter((other) => other.modules)
  const sameCrates = (other) =>
    ["from", "to"].every(
      (end) => crateOf(other[end], crates) === crateOf(entry[end], crates),
    )
  return (
    counted.find((other) => includeKey(other) === includeKey(entry)) ??
    counted.find((other) => !listed.has(includeKey(other)) && sameCrates(other))
  )
}

function countFailures(sources, entry, crates, before) {
  const { from, to } = entry
  if (!entry.modules)
    return [
      `${CRATE_INCLUDES}: ${includeKey(entry)} had "modules" and "files" on the base; keep them`,
    ]
  const modules = [...new Set([...entry.modules, ...(before?.modules ?? [])])]
  const files = filesThatUse(sources, { from, modules }, crates)
  const crate = crateOf(from, crates)
  if (files === 0) return [`${from}: nothing uses ${to} any more; remove it`]
  if (before?.files < files)
    return [
      `${CRATE_INCLUDES}: ${files} files of ${crate} use ${to}, and the base has ${before.files}. Test through a stand-in instead`,
    ]
  if (files !== entry.files)
    return [
      `${CRATE_INCLUDES}: ${files} files of ${crate} use ${to}, not ${entry.files}. If it fell, write the lower number; it may not rise`,
    ]
  return []
}

export function crateIncludeFailures(sources, table, crates, base = null) {
  const failures = []
  const times = new Map()
  const listed = new Set(table.includes.map(includeKey))
  for (const include of crateIncludes(sources, crates)) {
    const key = includeKey(include)
    times.set(key, (times.get(key) ?? 0) + 1)
    if (!listed.has(key))
      failures.push(
        `${include.from}: takes in ${include.to}, a file of another crate, so it is compiled in both. Depend on that crate, or move what both need to a crate below them`,
      )
    else if (!include.testOnly)
      failures.push(
        `${include.from}: takes in ${include.to} without #[cfg(test)] on it, so a program would hold it twice`,
      )
  }
  for (const entry of table.includes) {
    const found = times.get(includeKey(entry)) ?? 0
    if (found !== 1)
      failures.push(
        `${CRATE_INCLUDES}: ${includeKey(entry)} is in the source ${found} times, not once${found === 0 ? "; take it off" : ""}`,
      )
    else {
      const before = countedBefore(entry, listed, crates, base)
      if (entry.modules || before)
        failures.push(...countFailures(sources, entry, crates, before))
    }
  }
  return failures
}
