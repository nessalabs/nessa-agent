import { createInterface } from "node:readline"
import { readFileSync } from "node:fs"
import { REQUIRED_TOOLS } from "./mcp-conformance.mjs"

const mode = process.argv[2] ?? "conforming"
const schema = JSON.parse(
  readFileSync(new URL("../../protocol/providers/mcp/v1.json", import.meta.url), "utf8"),
)
const issue = (title) => ({
  kind: "issue",
  title,
  body: "",
  workflow: { state: "todo", native: "open", labels: [] },
  assignees: [],
  comments: [],
  reviewHandles: [],
})
const items = [
  {
    handle: "I_1",
    version: "v1",
    address: { scope: "fixture", item: "demo#1" },
    title: "First",
  },
  {
    handle: "I_2",
    version: "v1",
    address: { scope: "fixture", item: "demo#2" },
    title: "Second",
  },
]
const pages = {
  start: { cursor: "page-1", more: true, items: [items[0]] },
  "page-1": { cursor: "page-2", more: false, items: [items[1]] },
}
const put = ({ handle, version, address }) => ({
  kind: "put",
  handle,
  version,
  address,
  contentKind: "issue",
})

function result(value) {
  return {
    structuredContent: value,
    content: [{ type: "text", text: JSON.stringify(value) }],
  }
}
function failure(code) {
  return { ...result({ code }), isError: true }
}

const tools = {
  provider_describe: () =>
    result({ protocol: "nessa.provider/1", capabilities: ["read", "poll"], slots: [] }),
  provider_open: () =>
    result({ classification: "shareable", capabilities: ["read", "poll"] }),
  provider_changed: ({ cursor }) => {
    if (mode === "stuck")
      return result({
        classification: "shareable",
        page: { cursor: "stuck", more: true, changes: [] },
      })
    const page = pages[cursor ?? "start"]
    if (!page) return failure("cursorExpired")
    return result({
      classification: mode === "loosens" ? "localOnly" : "shareable",
      page: { cursor: page.cursor, more: page.more, changes: page.items.map(put) },
    })
  },
  provider_visible: ({ handle, version }) => {
    const item = items.find((entry) => entry.handle === handle)
    if (!item) return failure("revoked")
    if (item.version !== version) return failure("conflict")
    return result({ classification: "shareable" })
  },
  provider_read: ({ handle, version }) => {
    const item = items.find((entry) => entry.handle === handle)
    if (!item) return failure("revoked")
    if (item.version !== version && mode !== "answers-stale") return failure("conflict")
    return result({ classification: "shareable", content: issue(item.title), native: {} })
  },
  provider_comment: () => failure("unsupported"),
  provider_react: () => failure("unsupported"),
}

function listed(name) {
  const tool = {
    name,
    inputSchema: schema.$defs[`${name}.input`],
    outputSchema: schema.$defs[`${name}.output`],
  }
  if (mode === "no-output-schema") delete tool.outputSchema
  return tool
}

function answer(message) {
  switch (message.method) {
    case "initialize":
      return {
        protocolVersion: "2025-11-25",
        capabilities: { tools: {} },
        serverInfo: { name: "reference-provider", version: "1" },
      }
    case "tools/list":
      return { tools: REQUIRED_TOOLS.map(listed) }
    case "tools/call":
      return tools[message.params.name](message.params.arguments ?? {})
    default:
      return null
  }
}

const lines = createInterface({ input: process.stdin })
lines.on("line", (line) => {
  const message = JSON.parse(line)
  if (message.id === undefined) return
  process.stdout.write(
    JSON.stringify({ jsonrpc: "2.0", id: message.id, result: answer(message) }) + "\n",
  )
})
