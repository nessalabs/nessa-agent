import { readFileSync, writeFileSync } from "node:fs"
import { createInterface } from "node:readline"

const world = () => JSON.parse(readFileSync("world.json", "utf8"))
const save = (state) => writeFileSync("world.json", JSON.stringify(state, null, 2))

function result(value) {
  return {
    structuredContent: value,
    content: [{ type: "text", text: JSON.stringify(value) }],
  }
}
function failure(code) {
  return { ...result({ code }), isError: true }
}

const put = (handle, entry) => ({
  kind: "put",
  handle,
  address: { scope: entry.scope, item: entry.item },
  version: entry.version,
  contentKind: "issue",
  classification: entry.classification ?? "shareable",
})

function changed({ scope, cursor }) {
  const state = world()
  const size = state.page ?? 100
  const head = Math.max(state.log.length, state.floor ?? 0)
  if (cursor === null || cursor.startsWith("scan:")) {
    const [, offset, end] =
      cursor === null ? [null, "0", String(head)] : cursor.split(":")
    const current = Object.entries(state.items)
      .filter(([, entry]) => entry.scope === scope && !entry.gone)
      .sort(([a], [b]) => a.localeCompare(b))
    const from = Number(offset)
    const slice = current.slice(from, from + size)
    const more = from + size < current.length
    return result({
      page: {
        cursor: more ? `scan:${from + size}:${end}` : end,
        more,
        changes: slice.map(([handle, entry]) => put(handle, entry)),
      },
    })
  }
  const from = Number(cursor)
  if (!Number.isInteger(from) || from < (state.floor ?? 0) || from > head)
    return failure("cursorExpired")
  const slice = state.log.slice(from, from + size)
  const end = from + slice.length
  return result({
    page: {
      cursor: String(end),
      more: end < state.log.length,
      changes: slice
        .filter((entry) => entry.scope === scope)
        .map((entry) =>
          entry.kind === "remove"
            ? { kind: "remove", handle: entry.handle }
            : put(entry.handle, entry),
        ),
    },
  })
}

function current({ handle, version }) {
  const entry = world().items[handle]
  if (!entry || entry.gone) return [null, failure("gone")]
  if (entry.version !== version) return [null, failure("conflict")]
  return [entry, null]
}

const HANG = Symbol("hang")

function sent(state, tool, answer) {
  state.sent ??= {}
  state.sent[tool] = (state.sent[tool] ?? 0) + 1
  const lose = state.lose === tool
  if (lose) delete state.lose
  save(state)
  if (lose) process.exit(0)
  if (state.hang === tool) return HANG
  return result(answer)
}

const tools = {
  provider_describe: () =>
    result({ protocol: "nessa.provider/1", classification: "shareable", slots: [] }),
  provider_open: ({ scope }) =>
    (world().revoked ?? []).includes(scope)
      ? failure("revoked")
      : result({
          classification: "shareable",
          capabilities: world().capabilities ?? ["read", "poll", "comment", "react"],
        }),
  provider_changed: changed,
  provider_visible: (input) => {
    const [entry, refused] = current(input)
    return refused ?? result({ classification: entry.classification ?? "shareable" })
  },
  provider_read: (input) => {
    const [entry, refused] = current(input)
    if (refused) return refused
    return result({
      classification: entry.classification ?? "shareable",
      content: {
        kind: "issue",
        title: entry.title,
        body: entry.body ?? "",
        workflow: {
          state: entry.state ?? "todo",
          native: entry.state ?? "todo",
          labels: entry.labels ?? [],
        },
        assignees: [],
        comments: entry.comments ?? [],
        reviewHandles: [],
        reactions: [],
        url: `https://example.invalid/${encodeURIComponent(entry.item)}`,
      },
      native: { item: entry.item },
    })
  },
  provider_comment: (input) => {
    const [, refused] = current(input)
    if (refused) return refused
    const state = world()
    state.comments ??= {}
    state.comments[input.intent] ??= `C_${Object.keys(state.comments).length + 1}`
    return sent(state, "provider_comment", {
      classification: "shareable",
      comment: state.comments[input.intent],
    })
  },
  provider_react: (input) => {
    const [, refused] = current(input)
    if (refused) return refused
    const state = world()
    const target = input.target.kind === "issue" ? "issue" : input.target.comment
    state.reactions ??= {}
    state.reactions[`${input.handle}/${target}/${input.reaction}`] = input.on
    return sent(state, "provider_react", { classification: "shareable", on: input.on })
  },
}

function answer(message) {
  switch (message.method) {
    case "initialize":
      return {
        protocolVersion: "2025-11-25",
        capabilities: { tools: {} },
        serverInfo: { name: "scripted-provider", version: "1" },
      }
    case "tools/list":
      return {
        tools: Object.keys(tools).map((name) => ({
          name,
          inputSchema: { type: "object" },
          outputSchema: { type: "object" },
        })),
      }
    case "tools/call":
      return tools[message.params.name](message.params.arguments ?? {})
    default:
      return {}
  }
}

createInterface({ input: process.stdin }).on("line", (line) => {
  const message = JSON.parse(line)
  if (message.id === undefined) return
  const answered = answer(message)
  if (answered === HANG) return
  process.stdout.write(
    JSON.stringify({ jsonrpc: "2.0", id: message.id, result: answered }) + "\n",
  )
})
