import { writeSync } from "node:fs"
import { createInterface } from "node:readline"
import { REQUIRED_TOOLS, bundled } from "./mcp-conformance.mjs"

const mode = process.argv[2] ?? "conforming"
if (mode === "noisy") writeSync(2, "diagnostic\n".repeat(400_000))
const issue = (title, handle) => ({
  kind: "issue",
  title,
  body: "",
  workflow: { state: "todo", native: "open", labels: [] },
  assignees: [],
  comments: [],
  reviewHandles: [],
  reactions: [],
  url: `https://example.invalid/${handle}`,
})
const longest = "v".repeat(2048)
const items = [
  {
    handle: "I_1",
    version: mode === "longest-version" ? longest : "v1",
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
let replays = 0
const put = ({ handle, version, address }) => ({
  kind: "put",
  handle,
  version,
  address,
  contentKind: "issue",
  classification: mode === "loosens" ? "localOnly" : "shareable",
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
    result({ protocol: "nessa.provider/1", classification: "shareable", slots: [] }),
  provider_open: () =>
    mode === "throttles-open"
      ? failure("rateLimited")
      : result({
          classification: "shareable",
          capabilities:
            mode === "push-paged" ? ["read", "poll", "push"] : ["read", "poll"],
        }),
  provider_changed: ({ cursor }) => {
    if (mode === "scan-unsupported") return failure("unsupported")
    if (mode === "expires" && cursor === "page-1" && replays++ > 0)
      return failure("cursorExpired")
    if (mode === "stuck")
      return result({ page: { cursor: "stuck", more: true, changes: [] } })
    const page = pages[cursor ?? "start"]
    if (!page) return failure("cursorExpired")
    const changes = page.items.map(put)
    if (mode === "replay-differs" && cursor === "page-1" && replays++ > 0)
      changes.reverse().push(put(items[1]))
    return result({ page: { cursor: page.cursor, more: page.more, changes } })
  },
  provider_visible: ({ handle, version }) => {
    const item = items.find((entry) => entry.handle === handle)
    if (!item) return failure("gone")
    if (item.version !== version) return failure("conflict")
    return result({ classification: "shareable" })
  },
  provider_read: ({ handle, version }) => {
    if (mode === "read-unsupported") return failure("unsupported")
    if (mode === "races" && handle === "I_1") return failure("conflict")
    if (mode === "throttles-stale" && version !== "v1") return failure("rateLimited")
    const item = items.find((entry) => entry.handle === handle)
    if (!item) return failure("gone")
    if (item.version !== version && mode !== "answers-stale") return failure("conflict")
    return result({
      classification: "shareable",
      content: issue(item.title, handle),
      native: {},
    })
  },
  provider_comment: () =>
    mode === "ignores-capabilities"
      ? result({ classification: "shareable", comment: "C_1" })
      : failure("unsupported"),
  provider_react: () => failure("unsupported"),
}

function listed(name) {
  const tool = {
    name,
    inputSchema: bundled(`${name}.input`),
    outputSchema: bundled(`${name}.output`),
  }
  if (mode === "no-output-schema") delete tool.outputSchema
  if (mode === "loose-schema") tool.inputSchema = { type: "object" }
  return tool
}

function answer(message) {
  switch (message.method) {
    case "initialize":
      return {
        protocolVersion: "2025-11-25",
        capabilities: { tools: {}, resources: { subscribe: true } },
        serverInfo: { name: "reference-provider", version: "1" },
      }
    case "tools/list":
      return { tools: REQUIRED_TOOLS.map(listed) }
    case "tools/call":
      return tools[message.params.name](message.params.arguments ?? {})
    case "resources/list":
      return message.params?.cursor
        ? { resources: [{ uri: "nessa://provider/changes", name: "changes" }] }
        : { resources: [], nextCursor: "resources-2" }
    default:
      return null
  }
}

const lines = createInterface({ input: process.stdin })
lines.on("line", (line) => {
  const message = JSON.parse(line)
  if (message.id === undefined) return
  const version = message.params?.arguments?.version
  if (typeof version === "string" && version.length > 2048) {
    process.stdout.write(
      JSON.stringify({
        jsonrpc: "2.0",
        id: message.id,
        error: { code: -32602, message: "invalid params" },
      }) + "\n",
    )
    return
  }
  if (mode === "garbage" && message.method === "tools/list")
    process.stdout.write("not json\n")
  process.stdout.write(
    JSON.stringify({ jsonrpc: "2.0", id: message.id, result: answer(message) }) + "\n",
  )
})
