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
    let end = at
    while (masked.startsWith("#[", at)) {
      end = closing(masked, at + 1)
      attributes.push([at, end])
      at = end + /^\s*/.exec(masked.slice(end, end + 4096))[0].length
    }
    runs.push({ attributes, next: at, test: hasTestCfg(masked.slice(match.index, end)) })
    start.lastIndex = end
  }
  return runs
}

function inlineModules(masked, runs) {
  return [...masked.matchAll(/(?:\bpub(?:\([^)]*\))?\s+)?\bmod\s+(\w+)\s*\{/g)].map(
    (match) => {
      const open = match.index + match[0].length - 1
      const test = runs.some((run) => run.next === match.index && run.test)
      return { name: match[1], open, end: closing(masked, open), test }
    },
  )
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
  const modules = inlineModules(masked, runs)
  const folder = posix.dirname(from)
  const stem = posix.basename(from, ".rs")
  const owned = ["mod", "lib", "main"].includes(stem) ? folder : posix.join(folder, stem)
  const place = (at) => modules.filter((module) => module.open < at && at < module.end)
  const found = []
  for (const run of runs)
    for (const attribute of run.attributes) {
      const path = pathOf(masked, source, attribute)
      if (path?.target === undefined) continue
      const around = place(attribute[0])
      const base = around.length
        ? posix.join(owned, ...around.map((module) => module.name))
        : folder
      const test = path.test || run.test || around.some((module) => module.test)
      found.push({ to: posix.join(base, path.target), test })
    }
  for (const match of masked.matchAll(/\binclude!\s*[([{]/g)) {
    const open = match.index + match[0].length - 1
    const [first, ...rest] = literals(source.slice(open, closing(masked, open)))
    if (first === undefined || first === "OUT_DIR") continue
    const to =
      first === "CARGO_MANIFEST_DIR"
        ? posix.join(crate, rest.join(""))
        : posix.join(folder, [first, ...rest].join(""))
    const test =
      runs.some((run) => run.next === match.index && run.test) ||
      place(match.index).some((module) => module.test)
    found.push({ to, test })
  }
  return found
}

export function crateIncludes(sources, crates) {
  const found = []
  for (const [from, source] of sources) {
    const crate = crateOf(from, crates)
    if (crate === null) continue
    const tested = /^\/(?:tests|benches)\//.test(from.slice(crate.length))
    for (const { to, test } of includesOf(from, source, crate)) {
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
      const before = base?.includes.find(
        (other) => other.modules && includeKey(other) === includeKey(entry),
      )
      if (entry.modules || before)
        failures.push(...countFailures(sources, entry, crates, before))
    }
  }
  return failures
}
