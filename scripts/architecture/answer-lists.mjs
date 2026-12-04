import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"

const continuation =
  /^(?:next|cursor|complete|truncated|earlier|before|hasMore|more[A-Za-z]*)$/

export const knownGaps = {
  "CloudBoxesListResult.boxes": "nessalabs/nessa-agent#1730",
  "ConversationRecordsPageResult.records": "nessalabs/nessa-agent#1730",
  "CredentialListResult.credentials": "nessalabs/nessa-agent#1730",
  "DirectoryGrantsResult.grants": "nessalabs/nessa-agent#1730",
  "McpServersListResult.servers": "nessalabs/nessa-agent#1730",
  "PairingPendingResult.items": "nessalabs/nessa-agent#1730",
  "PeerFollowResult.conversations": "nessalabs/nessa-agent#1730",
  "ProductSessionReady.grants": "nessalabs/nessa-agent#1730",
  "TerminalResumeState.saved": "nessalabs/nessa-agent#1730",
  "AgentInstallOptionsResult.agents": "nessalabs/nessa-agent#1730",
  "AgentsListResult.agents": "nessalabs/nessa-agent#1730",
}

function resolver(defs) {
  return (schema) => {
    let current = schema
    while (current && typeof current === "object" && typeof current.$ref === "string")
      current = defs[current.$ref.split("/").at(-1)]
    return current ?? {}
  }
}

function resultNames(manifest) {
  const names = new Set()
  for (const method of Object.values(manifest.methods ?? {})) {
    const result = method?.result
    for (const name of Array.isArray(result) ? result : [result])
      if (typeof name === "string") names.add(name)
  }
  return [...names].sort()
}

export function answerLists(schema, manifest) {
  const defs = schema.$defs ?? {}
  const resolve = resolver(defs)
  const lists = []
  for (const name of resultNames(manifest)) {
    const properties = resolve(defs[name]).properties ?? {}
    const siblings = Object.keys(properties)
    for (const [field, raw] of Object.entries(properties)) {
      const list = resolve(raw)
      if (list.type !== "array") continue
      if (list.minItems !== undefined && list.minItems === list.maxItems) continue
      lists.push({
        id: `${name}.${field}`,
        maxItems: list.maxItems,
        whole: raw["x-whole"] ?? list["x-whole"],
        continued: siblings.some((sibling) => continuation.test(sibling)),
      })
    }
  }
  return lists
}

function capViolation(root, list) {
  const [file, name] = String(list.whole).split("#")
  if (!file || !name)
    return `x-whole must be "<repository path>#<name of the cap>", not "${list.whole}"`
  const path = join(root, file)
  if (!existsSync(path)) return `x-whole names ${file}, which does not exist`
  const text = readFileSync(path, "utf8")
  if (file.endsWith(".json")) {
    if (!(name in JSON.parse(text)))
      return `x-whole names ${name}, which ${file} does not hold`
    return undefined
  }
  const definition = new RegExp(
    `\\b(?:const|static|enum|struct|type|fn)\\s+${name}\\b(?:\\s*:\\s*[A-Za-z0-9_]+\\s*=\\s*([0-9_]+)\\s*;)?`,
  ).exec(text)
  if (!definition) return `x-whole names ${name}, which ${file} does not define`
  const cap =
    definition[1] === undefined ? undefined : Number(definition[1].replaceAll("_", ""))
  if (cap !== undefined && list.maxItems !== undefined && cap > list.maxItems)
    return `x-whole names ${name} = ${cap}, more than the answer's maxItems ${list.maxItems}`
  return undefined
}

export function answerListViolations(root, schema, manifest, gaps = knownGaps) {
  const violations = []
  const seen = new Set()
  for (const list of answerLists(schema, manifest)) {
    seen.add(list.id)
    const decided = list.continued || list.whole !== undefined
    if (gaps[list.id] !== undefined) {
      if (decided)
        violations.push(
          `${list.id} now says whether it is whole: take it out of knownGaps in scripts/architecture/answer-lists.mjs`,
        )
      continue
    }
    if (list.continued) continue
    if (list.whole === undefined) {
      violations.push(
        `${list.id} is a list in an answer with no way to say there is more: add a continuation beside it (next, cursor, more, complete) or mark it "x-whole": "<path>#<cap>" naming the write-side cap that keeps every row within maxItems. A list cut short with no marker reads as the whole list`,
      )
      continue
    }
    const problem = capViolation(root, list)
    if (problem) violations.push(`${list.id}: ${problem}`)
  }
  for (const id of Object.keys(gaps))
    if (!seen.has(id))
      violations.push(
        `${id} is in knownGaps but is no longer an answer list: take it out`,
      )
  return violations
}
