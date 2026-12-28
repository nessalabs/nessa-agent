import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { isDeepStrictEqual } from "node:util"
import Ajv2020 from "ajv/dist/2020.js"
import { loadProductProtocol } from "../product-protocol/load-product.mjs"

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
const MAX_MESSAGE = 1024 * 1024
const MAX_NATIVE = 64 * 1024
const BYTE_LIMITS = { "provider_comment.input": { body: 64 * 1024 } }

function withinByteLimits(def, input) {
  const limits = BYTE_LIMITS[def] ?? {}
  return Object.entries(limits).every(
    ([field, bytes]) =>
      typeof input[field] !== "string" || Buffer.byteLength(input[field]) <= bytes,
  )
}
const CHANGES = "nessa://provider/changes"

function load(path) {
  return JSON.parse(
    readFileSync(new URL("../../protocol/" + path, import.meta.url), "utf8"),
  )
}

const documents = {
  "nessa://protocol/product/v1": loadProductProtocol().schema,
  "nessa://protocol/providers/mcp/v1": load("providers/mcp/v1.json"),
}
const ajv = new Ajv2020({ strict: false })
for (const document of Object.values(documents)) ajv.addSchema(document)
const schemaFor = (def) =>
  ajv.getSchema(`nessa://protocol/providers/mcp/v1#/$defs/${def}`)

function bundled(def, base = "nessa://protocol/providers/mcp/v1") {
  function resolve(node, from) {
    if (Array.isArray(node)) return node.map((entry) => resolve(entry, from))
    if (!node || typeof node !== "object") return node
    if (typeof node.$ref === "string") {
      const [target, pointer] = node.$ref.split("#")
      const document = target || from
      const name = pointer.replace("/$defs/", "")
      return resolve(documents[document].$defs[name], document)
    }
    return Object.fromEntries(Object.entries(node).map(([k, v]) => [k, resolve(v, from)]))
  }
  return resolve(documents[base].$defs[def], base)
}

function connect(command, args, timeoutMs, problems) {
  const child = spawn(command, args, {
    stdio: ["pipe", "pipe", "pipe"],
    env: { PATH: process.env.PATH ?? "" },
  })
  const waiting = new Map()
  let buffer = ""
  let next = 1
  function abandon(reason) {
    for (const entry of waiting.values()) {
      clearTimeout(entry.timer)
      entry.reject(new Error(reason))
    }
    waiting.clear()
  }
  child.stderr.resume()
  child.on("error", (error) => abandon(`provider did not start: ${error.code}`))
  child.on("exit", () => abandon("provider exited"))
  child.stdin.on("error", () => abandon("provider closed its input"))
  child.stdout.setEncoding("utf8")
  child.stdout.on("data", (text) => {
    buffer += text
    if (buffer.length > MAX_MESSAGE && !buffer.includes("\n")) {
      problems.push("message over 1 MiB")
      child.kill()
      return
    }
    for (let end = buffer.indexOf("\n"); end >= 0; end = buffer.indexOf("\n")) {
      const line = buffer.slice(0, end)
      buffer = buffer.slice(end + 1)
      if (!line.trim()) continue
      if (Buffer.byteLength(line) > MAX_MESSAGE) {
        problems.push("message over 1 MiB")
        continue
      }
      let message
      try {
        message = JSON.parse(line)
      } catch {
        problems.push("provider wrote a line that is not JSON")
        continue
      }
      const entry = waiting.get(message.id)
      if (!entry) continue
      waiting.delete(message.id)
      clearTimeout(entry.timer)
      entry.resolve(message)
    }
  })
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

async function listAll(session, method, field) {
  const entries = []
  let cursor
  for (let count = 0; count < MAX_PAGES; count++) {
    const answer = await session.request(method, cursor ? { cursor } : {})
    entries.push(...(answer.result?.[field] ?? []))
    cursor = answer.result?.nextCursor
    if (!cursor) break
  }
  return entries
}

async function checkProvider({
  command,
  args = [],
  scope,
  timeoutMs = 5000,
  maxScanPages = MAX_PAGES,
}) {
  const problems = []
  const inconclusive = []
  const verdict = () =>
    inconclusive.length
      ? { ok: false, problems, inconclusive }
      : { ok: problems.length === 0, problems }
  const session = connect(command, args, timeoutMs, problems)
  async function call(name, input) {
    if (!schemaFor(`${name}.input`)(input) || !withinByteLimits(`${name}.input`, input))
      throw new Error(`kit defect: ${name} input is outside the contract`)
    const answer = await session.request("tools/call", { name, arguments: input })
    if (answer.error) return { failure: { code: "unavailable" } }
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
  async function owe(name, input, races = []) {
    const answer = await call(name, input)
    const code = answer?.failure?.code
    if (answer?.value) return answer
    if (code === "rateLimited" || races.includes(code))
      inconclusive.push(`${name}: not exercised, the provider answered ${code}`)
    else problems.push(`${name}: a required check could not run (${code ?? "no answer"})`)
    return answer
  }
  async function expect(name, input, codes, message) {
    const answer = await call(name, input)
    const code = answer?.failure?.code
    if (codes.includes(code)) return
    if (code === "rateLimited")
      inconclusive.push(`${name}: not exercised, the provider answered ${code}`)
    else problems.push(message)
  }

  try {
    const started = await session.request("initialize", {
      protocolVersion: "2025-11-25",
      capabilities: {},
      clientInfo: { name: "nessa-provider-conformance", version: "1" },
    })
    session.notify("notifications/initialized", {})
    const server = started.result?.capabilities ?? {}
    const byName = new Map(
      (await listAll(session, "tools/list", "tools")).map((tool) => [tool.name, tool]),
    )
    for (const name of REQUIRED_TOOLS) {
      const tool = byName.get(name)
      if (!tool) problems.push(`${name}: not listed`)
      else if (!tool.outputSchema) problems.push(`${name}: no outputSchema`)
      else if (
        !isDeepStrictEqual(tool.inputSchema, bundled(`${name}.input`)) ||
        !isDeepStrictEqual(tool.outputSchema, bundled(`${name}.output`))
      )
        problems.push(`${name}: listed schema is not the contract's`)
    }
    if (problems.length) return verdict()

    await owe("provider_describe", {})
    const opened = await owe("provider_open", { scope })
    if (!opened?.value) return verdict()
    const capabilities = new Set(opened.value.capabilities)

    if (capabilities.has("push")) {
      if (!server.resources?.subscribe)
        problems.push("push: no resources.subscribe capability")
      const listed = await listAll(session, "resources/list", "resources")
      if (!listed.some((resource) => resource.uri === CHANGES))
        problems.push(`push: ${CHANGES} not listed`)
    }
    for (const [capability, tool, input] of [
      ["comment", "provider_comment", { body: "conformance" }],
      [
        "react",
        "provider_react",
        { target: { kind: "issue" }, reaction: "eyes", on: true },
      ],
    ]) {
      if (capabilities.has(capability)) continue
      await expect(
        tool,
        {
          scope,
          handle: "conformance",
          version: "conformance",
          intent: "conformance",
          ...input,
        },
        ["unsupported"],
        `${tool}: answered without the ${capability} capability`,
      )
    }

    const pages = []
    const latest = new Map()
    let cursor = null
    const scans = capabilities.has("read")
    if (!scans)
      await expect(
        "provider_changed",
        { scope, cursor },
        ["unsupported"],
        "provider_changed: answered without the read capability",
      )
    let finished = !scans
    for (let count = 0; scans && count < maxScanPages; count++) {
      const answer = await owe(
        "provider_changed",
        { scope, cursor },
        cursor ? ["cursorExpired"] : [],
      )
      if (!answer?.value) break
      const { page } = answer.value
      pages.push({ cursor, answer: answer.value })
      for (const change of page.changes) {
        if (change.kind === "put") latest.set(change.handle, change)
        else latest.delete(change.handle)
      }
      if (!page.more) {
        finished = true
        break
      }
      if (page.cursor === cursor) {
        problems.push("provider_changed: more=true without advancing the cursor")
        break
      }
      cursor = page.cursor
    }

    if (!finished && !problems.some((problem) => problem.startsWith("provider_changed")))
      inconclusive.push(
        `provider_changed: the scan needs more than ${maxScanPages} pages (raise --max-scan-pages)`,
      )
    for (const { cursor: from, answer } of pages) {
      if (from === null) continue
      const replay = await owe("provider_changed", { scope, cursor: from }, [
        "cursorExpired",
      ])
      if (!replay?.value) break
      if (!isDeepStrictEqual(replay.value, answer)) {
        problems.push("provider_changed: replaying a cursor gave a different page")
        break
      }
    }

    for (const change of latest.values()) {
      const target = { scope, handle: change.handle, version: change.version }
      const visible = await owe("provider_visible", target, ["conflict", "gone"])
      if (!visible?.value) continue
      if (STRICTNESS[visible.value.classification] < STRICTNESS[change.classification])
        problems.push(`provider_visible: ${change.handle} loosened its classification`)
      const read = await owe("provider_read", target, ["conflict", "gone"])
      if (!read?.value) continue
      if (read.value.content.kind !== change.contentKind)
        problems.push(`provider_read: ${change.handle} is not the kind its change named`)
      if (
        STRICTNESS[read.value.classification] < STRICTNESS[visible.value.classification]
      )
        problems.push(`provider_read: ${change.handle} loosened its classification`)
      if (Buffer.byteLength(JSON.stringify(read.value.native)) > MAX_NATIVE)
        problems.push(`provider_read: ${change.handle} native is over 64 KiB`)
      await expect(
        "provider_read",
        { ...target, version: change.version === "unknown" ? "unknown-2" : "unknown" },
        ["conflict", "gone"],
        `provider_read: ${change.handle} answered an unknown version`,
      )
    }
  } catch (error) {
    problems.push(error.message)
  } finally {
    session.close()
  }
  return verdict()
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [, , ...rest] = process.argv
  const split = rest.indexOf("--")
  const options = split < 0 ? rest : rest.slice(0, split)
  const [command, ...args] = split < 0 ? [] : rest.slice(split + 1)
  const scope = options[options.indexOf("--scope") + 1]
  if (!command || !options.includes("--scope") || !scope) {
    process.stderr.write(
      "usage: mcp-conformance.mjs --scope <scope> [--max-scan-pages <n>] -- <command> [args…]\n",
    )
    process.exit(2)
  }
  const pagesAt = options.indexOf("--max-scan-pages")
  const maxScanPages = pagesAt < 0 ? MAX_PAGES : Number(options[pagesAt + 1])
  const result = await checkProvider({ command, args, scope, maxScanPages })
  process.stdout.write(JSON.stringify(result) + "\n")
  process.exit(result.ok ? 0 : 1)
}

export { REQUIRED_TOOLS, bundled, checkProvider, withinByteLimits }
