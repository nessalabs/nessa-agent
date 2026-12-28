const MACOS_GATE = /#\[cfg\((?:[^)]*\W)?target_os\s*=\s*"macos"/
const TEST_GATE = /#\[cfg\((?:[^)]*\W)?test\W/
const TEST_ATTRIBUTE = /#\[test\]/

const MODULE_DECLARATION = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([a-z_][a-z0-9_]*)\s*;/

export const EVERY_PLATFORM = "every-platform"
export const MACOS_ONLY = "macos-only"
export const TEST_ONLY = "test-only"

function attributesAbove(lines, index) {
  const collected = []
  for (let above = index - 1; above >= 0; above -= 1) {
    const line = lines[above].trim()
    if (line.startsWith("#[") || line.startsWith("#![")) collected.push(line)
    else if (line.startsWith("//") || line === "") continue
    else break
  }
  return collected.join("\n")
}

export function declaredModules(source) {
  const lines = source.split("\n")
  const found = []
  lines.forEach((line, index) => {
    const match = MODULE_DECLARATION.exec(line)
    if (!match) return
    const attributes = attributesAbove(lines, index)
    found.push({
      name: match[1],
      gate: gateFrom(attributes),
    })
  })
  return found
}

function gateFrom(attributes) {
  if (MACOS_GATE.test(attributes)) return MACOS_ONLY
  if (TEST_GATE.test(attributes) || TEST_ATTRIBUTE.test(attributes)) return TEST_ONLY
  return EVERY_PLATFORM
}

export function modulePaths(declaringPath, name) {
  const directory =
    declaringPath.endsWith("/main.rs") ||
    declaringPath.endsWith("/lib.rs") ||
    declaringPath.endsWith("/mod.rs")
      ? declaringPath.replace(/\/[^/]+$/, "")
      : declaringPath.replace(/\.rs$/, "")
  return [`${directory}/${name}.rs`, `${directory}/${name}/mod.rs`]
}

export function fileGates(sources, root) {
  const gates = new Map([[root, EVERY_PLATFORM]])
  const queue = [root]
  while (queue.length > 0) {
    const path = queue.shift()
    const parent = gates.get(path)
    for (const { name, gate } of declaredModules(sources.get(path) ?? "")) {
      const child = modulePaths(path, name).find((candidate) => sources.has(candidate))
      if (!child || gates.has(child)) continue
      gates.set(child, parent === EVERY_PLATFORM ? gate : parent)
      queue.push(child)
    }
  }
  return gates
}

const ITEM_DECLARATION =
  /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+|async\s+|extern\s+"[^"]*"\s+)*(fn|const|static|struct|enum|union|trait|type|mod)\s+([A-Za-z_][A-Za-z0-9_]*)/

export function topLevelItems(source, fileGate = EVERY_PLATFORM) {
  const lines = source.split("\n")
  const items = []
  let depth = 0
  let open = null
  lines.forEach((line, index) => {
    if (depth === 0 && open === null) {
      const match = ITEM_DECLARATION.exec(line)
      if (match) {
        const attributes = attributesAbove(lines, index)
        const own = gateFrom(attributes)
        open = {
          kind: match[1],
          name: match[2],
          from: index,
          to: index,
          gate: fileGate === EVERY_PLATFORM ? own : fileGate,
        }
      }
    }
    const before = depth
    for (const character of line) {
      if (character === "{") depth += 1
      else if (character === "}") depth -= 1
    }
    if (open && depth === 0 && (before > 0 || line.includes(";") || line.includes("}"))) {
      open.to = index
      items.push(open)
      open = null
    }
  })
  if (open) {
    open.to = lines.length - 1
    items.push(open)
  }
  return items
}

function gateOfLine(items, fileGate, index) {
  const holder = items.find((item) => index >= item.from && index <= item.to)
  return holder ? holder.gate : fileGate
}

const REACHED_FROM_OUTSIDE = ["main"]

const slashed = (path) => path.replaceAll("\\", "/")

export function unreachableOffMacos(given, givenRoot, spared = REACHED_FROM_OUTSIDE) {
  const sources = new Map([...given].map(([path, source]) => [slashed(path), source]))
  const gates = fileGates(sources, slashed(givenRoot))
  const parsed = new Map()
  for (const [path, source] of sources) {
    const gate = gates.get(path) ?? EVERY_PLATFORM
    parsed.set(path, {
      gate,
      items: topLevelItems(source, gate),
      lines: source.split("\n"),
    })
  }

  const mentionedOffMacos = (name, skip) => {
    const word = new RegExp(`\\b${name}\\b`)
    for (const [path, file] of parsed) {
      for (let index = 0; index < file.lines.length; index += 1) {
        if (skip(path, index)) continue
        if (gateOfLine(file.items, file.gate, index) !== EVERY_PLATFORM) continue
        if (word.test(file.lines[index].replace(/\/\/.*$/, ""))) return true
      }
    }
    return false
  }

  const findings = []
  for (const [path, file] of parsed) {
    if (file.gate !== EVERY_PLATFORM) continue
    for (const item of file.items) {
      if (item.gate !== EVERY_PLATFORM || spared.includes(item.name)) continue
      const ownFile =
        item.kind === "mod"
          ? modulePaths(path, item.name).find((candidate) => sources.has(candidate))
          : undefined
      const declaration = (at, index) =>
        at === ownFile || (at === path && index >= item.from && index <= item.to)
      if (mentionedOffMacos(item.name, declaration)) continue
      findings.push({ path, name: item.name, kind: item.kind, line: item.from + 1 })
    }
  }
  return findings
}
