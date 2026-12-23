import { posix } from "node:path"

export const CRATE_INCLUDES = "scripts/architecture/crate-includes.json"

const ATTRIBUTE =
  /((?:^[ \t]*#\[[^\n]*\][ \t]*\n)*)^[ \t]*#\[[^\n]*\bpath\s*=\s*"([^"]+)"/gm

const INCLUDE = /()\binclude!\s*[({[]\s*"([^"]+\.rs)"/g

const TEST_ONLY = /#\[cfg\(test\)\]/

const includeKey = ({ from, to }) => `${from} -> ${to}`

const crateOf = (path) => /^crates\/[^/]+(?=\/)/.exec(path)?.[0] ?? null

export function crateIncludes(sources) {
  const found = []
  for (const [from, text] of sources)
    for (const [, before, target] of [
      ...text.matchAll(ATTRIBUTE),
      ...text.matchAll(INCLUDE),
    ]) {
      const to = posix.normalize(posix.join(posix.dirname(from), target))
      const other = crateOf(to)
      if (other === null || other === crateOf(from)) continue
      found.push({
        from,
        to,
        testOnly: !from.includes("/src/") || TEST_ONLY.test(before),
      })
    }
  return found
}

function groupItems(text, start) {
  const names = []
  let depth = 0
  let item = ""
  for (let at = start; at < text.length; at += 1) {
    const char = text[at]
    if (char === "}" && depth === 0) break
    if (char === "{") depth += 1
    if (char === "}") depth -= 1
    if (char === "," && depth === 0) {
      names.push(item)
      item = ""
    } else item += char
  }
  return [...names, item].map((name) => name.trim().split(/\W/)[0])
}

function names(text, modules) {
  for (const match of text.matchAll(/\bcrate::(?:(\w+)|\{)/g)) {
    const used = match[1] ? [match[1]] : groupItems(text, match.index + match[0].length)
    if (used.some((name) => modules.includes(name))) return true
  }
  return false
}

export function filesThatUse(sources, { from, modules }) {
  return [...sources].filter(
    ([path, text]) => crateOf(path) === crateOf(from) && names(text, modules),
  ).length
}

function countFailures(sources, entry, base) {
  const { from, to } = entry
  const files = filesThatUse(sources, entry)
  const before = base?.includes.find((other) => includeKey(other) === includeKey(entry))
  if (files === 0) return [`${from}: nothing uses ${to} any more; remove it`]
  if (before?.files < files)
    return [
      `${CRATE_INCLUDES}: ${files} files of ${crateOf(from)} use ${to}, and the base has ${before.files}. Test through a stand-in instead`,
    ]
  if (files !== entry.files)
    return [
      `${CRATE_INCLUDES}: ${files} files of ${crateOf(from)} use ${to}, not ${entry.files}. If it fell, write the lower number; it may not rise`,
    ]
  return []
}

export function crateIncludeFailures(sources, table, base = null) {
  const failures = []
  const times = new Map()
  const listed = new Set(table.includes.map(includeKey))
  for (const include of crateIncludes(sources)) {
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
    else if (entry.modules) failures.push(...countFailures(sources, entry, base))
  }
  return failures
}
