import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"

const continuationNames = [
  "next",
  "cursor",
  "more",
  "hasMore",
  "moreEntries",
  "complete",
  "truncated",
  "earlier",
  "before",
]
const continuation = new RegExp(`^(?:${continuationNames.join("|")})$`)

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
  "ConversationEarlier.messages": "nessalabs/nessa-agent#1730",
  "ConversationEarlier.tools": "nessalabs/nessa-agent#1730",
  "ConversationEarlier.handoffs": "nessalabs/nessa-agent#1730",
  "ConversationListResult.conversations": "nessalabs/nessa-agent#1730",
  "ConversationListResult.sharedConversationIds": "nessalabs/nessa-agent#1730",
  "ConversationView.messages": "nessalabs/nessa-agent#1730",
  "ConversationView.pending": "nessalabs/nessa-agent#1730",
  "ConversationView.permissions": "nessalabs/nessa-agent#1730",
  "ConversationView.tools": "nessalabs/nessa-agent#1730",
  "ConversationView.setup": "nessalabs/nessa-agent#1730",
  "ConversationView.artifacts": "nessalabs/nessa-agent#1730",
  "ConversationView.notes": "nessalabs/nessa-agent#1730",
  "ConversationView.handoffs": "nessalabs/nessa-agent#1730",
  "ConversationView.unreadable": "nessalabs/nessa-agent#1730",
  "ConversationView.questions": "nessalabs/nessa-agent#1730",
  "ConversationView.approvalModes": "nessalabs/nessa-agent#1730",
  "IssueReadGithubResult.pullRequests": "nessalabs/nessa-agent#1730",
  "IssueReadGithubResult.issues": "nessalabs/nessa-agent#1730",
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
    const fields = Object.entries(properties).filter(([, raw]) => {
      const list = resolve(raw)
      return (
        list.type === "array" &&
        !(list.minItems !== undefined && list.minItems === list.maxItems)
      )
    })
    const continues = Object.entries(properties).filter(([sibling]) =>
      continuation.test(sibling),
    )
    for (const [field, raw] of fields) {
      const list = resolve(raw)
      lists.push({
        id: `${name}.${field}`,
        maxItems: list.maxItems,
        whole: raw["x-whole"] ?? list["x-whole"],
        continued: continues.some(([, marker]) =>
          typeof marker["x-continues"] === "string"
            ? marker["x-continues"].split(/\s+/).includes(field)
            : fields.length === 1,
        ),
      })
    }
  }
  return lists
}

function capViolation(root, list) {
  const [file, cap = ""] = String(list.whole).split("#")
  const [, name, extra = "0"] = /^([^+]*)(?:\+([0-9]+))?$/.exec(cap) ?? []
  if (!file || !name)
    return `x-whole must be "<repository path>#<name of the cap>" or "…#<name>+<rows the answer adds>", not "${list.whole}"`
  const path = join(root, file)
  if (!existsSync(path)) return `x-whole names ${file}, which does not exist`
  const text = readFileSync(path, "utf8")
  if (file.endsWith(".mjs")) {
    const [definition, field] = list.id.split(".")
    const sets = new RegExp(
      `\\$defs\\.${definition}\\.properties\\.${field}\\.maxItems\\s*=\\s*${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\b`,
    )
    if (sets.test(text)) return undefined
    return `x-whole names ${file}, which does not set ${field}'s maxItems from ${name}`
  }
  const size = capSize(file, name, text)
  if (typeof size === "string") return size
  const bound = size + Number(extra)
  if (list.maxItems === undefined)
    return `x-whole needs a maxItems on the list to compare ${cap} with`
  if (bound > list.maxItems)
    return `x-whole names ${cap}, which allows ${bound}, more than the answer's maxItems ${list.maxItems}`
  return undefined
}

function capSize(file, name, text) {
  if (file.endsWith(".json")) {
    const value = JSON.parse(text)[name]
    if (value === undefined) return `x-whole names ${name}, which ${file} does not hold`
    return Array.isArray(value) ? value.length : Object.keys(value).length
  }
  const constant = new RegExp(
    `\\b(?:const|static)\\s+${name}\\s*:\\s*[A-Za-z0-9_]+\\s*=\\s*([^;]+);`,
  ).exec(text)
  if (constant) {
    const literal = constant[1].trim().replaceAll("_", "")
    if (!/^[0-9]+$/.test(literal))
      return `x-whole names ${name}, whose value is not a plain number: point at the constant that holds the number`
    return Number(literal)
  }
  const enumeration = new RegExp(`\\benum\\s+${name}\\s*\\{([^}]*)\\}`).exec(text)
  if (enumeration)
    return enumeration[1]
      .replace(/\/\/[^\n]*|#\[[^\]]*\]/g, "")
      .split(",")
      .filter((variant) => /^\s*[A-Z]\w*\s*$/.test(variant)).length
  return `x-whole names ${name}, which ${file} does not define as a number constant, an enum without fields, or a JSON entry`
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
        `${list.id} is a list in an answer with no way to say there is more: add a continuation beside it (${continuationNames.join(", ")}) or mark it "x-whole": "<path>#<cap>" naming the write-side cap that keeps every row within maxItems (this check confirms the cap exists and fits, review confirms writes enforce it). When an answer has several lists, a continuation names the lists it covers with "x-continues": "<list> <list>". A list cut short with no marker reads as the whole list`,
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
