import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { isDeepStrictEqual } from "node:util"
import Ajv2020 from "ajv/dist/2020.js"

const REQUIRED_TOOLS = [
  "provider_describe",
  "provider_open",
  "provider_changed",
  "provider_visible",
  "provider_read",
  "provider_comment",
  "provider_react",
]
const MAX_PAGES = 64

function load(path) {
  return JSON.parse(
    readFileSync(new URL("../../protocol/" + path, import.meta.url), "utf8"),
  )
}

const ajv = new Ajv2020({ strict: false })
ajv.addSchema(load("product/v1.json"))
ajv.addSchema(load("providers/v1.json"))
ajv.addSchema(load("providers/mcp/v1.json"))
const schemaFor = (def) =>
  ajv.getSchema(`nessa://protocol/providers/mcp/v1#/$defs/${def}`)

function connect(command, args, timeoutMs) {
  const child = spawn(command, args, {
    stdio: ["pipe", "pipe", "pipe"],
    env: { PATH: process.env.PATH ?? "" },
  })
  const waiting = new Map()
  let buffer = ""
  let next = 1
  child.stdout.setEncoding("utf8")
  child.stdout.on("data", (text) => {
    buffer += text
    for (let end = buffer.indexOf("\n"); end >= 0; end = buffer.indexOf("\n")) {
      const line = buffer.slice(0, end)
      buffer = buffer.slice(end + 1)
      if (!line.trim()) continue
      const message = JSON.parse(line)
      const entry = waiting.get(message.id)
      if (!entry) continue
      waiting.delete(message.id)
      clearTimeout(entry.timer)
      entry.resolve(message)
    }
  })
  function abandon(reason) {
    for (const entry of waiting.values()) {
      clearTimeout(entry.timer)
      entry.reject(new Error(reason))
    }
    waiting.clear()
  }
  child.on("error", (error) => abandon(`provider did not start: ${error.code}`))
  child.on("exit", () => abandon("provider exited"))
  function request(method, params) {
    const id = next++
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n")
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        waiting.delete(id)
        reject(new Error(`${method} timed out`))
      }, timeoutMs)
      waiting.set(id, { resolve, reject, timer })
    })
  }
  function notify(method, params) {
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method, params }) + "\n")
  }
  return { request, notify, close: () => child.kill() }
}

const STRICTNESS = { shareable: 0, localOnly: 1 }

async function checkProvider({ command, args = [], scope, timeoutMs = 5000 }) {
  const problems = []
  const session = connect(command, args, timeoutMs)
  async function call(name, input) {
    const answer = await session.request("tools/call", { name, arguments: input })
    if (answer.error) {
      problems.push(`${name}: JSON-RPC error ${answer.error.code}`)
      return null
    }
    const value = answer.result?.structuredContent
    if (answer.result?.isError) {
      if (!schemaFor("failure")(value))
        problems.push(`${name}: failure is not a provider failure`)
      return { failure: value }
    }
    if (!schemaFor(`${name}.output`)(value))
      problems.push(`${name}: output does not match its schema`)
    return { value }
  }
  try {
    await session.request("initialize", {
      protocolVersion: "2025-11-25",
      capabilities: {},
      clientInfo: { name: "nessa-provider-conformance", version: "1" },
    })
    session.notify("notifications/initialized", {})
    const listed = (await session.request("tools/list", {})).result?.tools ?? []
    const byName = new Map(listed.map((tool) => [tool.name, tool]))
    for (const name of REQUIRED_TOOLS) {
      if (!byName.has(name)) problems.push(`${name}: not listed`)
      else if (!byName.get(name).outputSchema) problems.push(`${name}: no outputSchema`)
    }
    if (problems.length) return { ok: false, problems }

    await call("provider_describe", {})
    const opened = await call("provider_open", { scope })
    if (!opened?.value)
      return { ok: false, problems: [...problems, "provider_open: scope not opened"] }

    const pages = []
    const latest = new Map()
    let cursor = null
    for (let count = 0; count < MAX_PAGES; count++) {
      const answer = await call("provider_changed", { scope, cursor })
      if (!answer?.value) break
      const { classification, page } = answer.value
      pages.push({ cursor, answer: answer.value })
      for (const change of page.changes) {
        if (change.kind === "put") latest.set(change.handle, { change, classification })
        else latest.delete(change.handle)
      }
      if (!page.more) break
      if (page.cursor === cursor) {
        problems.push("provider_changed: more=true without advancing the cursor")
        break
      }
      cursor = page.cursor
      if (count === MAX_PAGES - 1) problems.push("provider_changed: scan did not finish")
    }

    if (pages.length) {
      const replay = await call("provider_changed", { scope, cursor: pages[0].cursor })
      if (replay?.value && !isDeepStrictEqual(replay.value, pages[0].answer))
        problems.push("provider_changed: replaying a cursor gave a different page")
    }

    for (const { change, classification } of latest.values()) {
      const target = { handle: change.handle, version: change.version }
      const visible = await call("provider_visible", target)
      if (!visible?.value) continue
      if (STRICTNESS[visible.value.classification] < STRICTNESS[classification])
        problems.push(`provider_visible: ${change.handle} loosened its classification`)
      const read = await call("provider_read", target)
      if (!read?.value) continue
      if (read.value.content.kind !== change.contentKind)
        problems.push(`provider_read: ${change.handle} is not the kind its change named`)
      if (
        STRICTNESS[read.value.classification] < STRICTNESS[visible.value.classification]
      )
        problems.push(`provider_read: ${change.handle} loosened its classification`)
      const stale = await call("provider_read", {
        ...target,
        version: `${change.version}-superseded`,
      })
      if (stale && !["conflict", "revoked"].includes(stale.failure?.code))
        problems.push(`provider_read: ${change.handle} answered an unknown version`)
    }
  } catch (error) {
    problems.push(error.message)
  } finally {
    session.close()
  }
  return { ok: problems.length === 0, problems }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [, , ...rest] = process.argv
  const split = rest.indexOf("--")
  const options = split < 0 ? rest : rest.slice(0, split)
  const [command, ...args] = split < 0 ? [] : rest.slice(split + 1)
  const scope = options[options.indexOf("--scope") + 1]
  if (!command || !options.includes("--scope") || !scope) {
    process.stderr.write(
      "usage: mcp-conformance.mjs --scope <scope> -- <command> [args…]\n",
    )
    process.exit(2)
  }
  const result = await checkProvider({ command, args, scope })
  process.stdout.write(JSON.stringify(result) + "\n")
  process.exit(result.ok ? 0 : 1)
}

export { REQUIRED_TOOLS, checkProvider }
