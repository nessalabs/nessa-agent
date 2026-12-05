import { execFile } from "node:child_process"
import { createHash } from "node:crypto"
import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { promisify } from "node:util"

const run = promisify(execFile)

export const ANTHROPIC_VERSION = "2023-06-01"
export const DEFAULT_HELPER_TTL_MS = 300_000
export const RETRIED = [429, 500, 529]
export const MAX_RETRIES = 3
export const MAX_RETRY_WAIT_MS = 2_000
export const FORBIDDEN_RETRIES = { anthropic: 10, responses: 5 }

export function print(secret) {
  return secret ? createHash("sha256").update(secret).digest("hex").slice(0, 16) : "none"
}

const BARE_KEY = /[A-Za-z0-9_-]/

function ownTable(table, key) {
  if (!Object.hasOwn(table, key)) put(table, key, Object.create(null))
  const value = table[key]
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new Error(`config.toml: ${key} is not a table`)
  return value
}

function put(table, key, value) {
  Object.defineProperty(table, key, {
    value,
    enumerable: true,
    writable: true,
    configurable: true,
  })
}

const ESCAPES = {
  b: "\b",
  t: "\t",
  n: "\n",
  f: "\f",
  r: "\r",
  e: "\x1b",
  '"': '"',
  "\\": "\\",
}
const HEX = { x: 2, u: 4, U: 8 }

export function parseToml(text) {
  let at = 0
  const fail = (what) => {
    const line = text.slice(0, at).split("\n").length
    throw new Error(`config.toml: ${what} on line ${line}`)
  }
  const newlineAt = () =>
    text[at] === "\n" ? 1 : text[at] === "\r" && text[at + 1] === "\n" ? 2 : 0
  const space = () => {
    while (text[at] === " " || text[at] === "\t") at += 1
  }
  const comment = () => {
    if (text[at] !== "#") return
    while (at < text.length && !newlineAt()) at += 1
  }
  const gap = () => {
    for (;;) {
      space()
      comment()
      const width = newlineAt()
      if (!width) return
      at += width
    }
  }
  const endOfStatement = () => {
    space()
    comment()
    if (at >= text.length) return
    const width = newlineAt()
    if (!width) fail("unexpected text")
    at += width
  }
  const escaped = () => {
    const kind = text[at + 1]
    if (Object.hasOwn(ESCAPES, kind)) {
      at += 2
      return ESCAPES[kind]
    }
    if (Object.hasOwn(HEX, kind)) {
      const digits = text.slice(at + 2, at + 2 + HEX[kind])
      if (digits.length !== HEX[kind] || !/^[0-9A-Fa-f]+$/.test(digits))
        fail("bad escape")
      at += 2 + HEX[kind]
      return String.fromCodePoint(parseInt(digits, 16))
    }
    fail("bad escape")
  }
  const lineEndingBackslash = () => {
    let ahead = at + 1
    while (text[ahead] === " " || text[ahead] === "\t") ahead += 1
    if (text[ahead] !== "\n" && !(text[ahead] === "\r" && text[ahead + 1] === "\n"))
      return false
    at = ahead
    while (" \t\r\n".includes(text[at]) && at < text.length) at += 1
    return true
  }
  const basic = () => {
    const multi = text.startsWith('"""', at)
    at += multi ? 3 : 1
    if (multi) at += newlineAt()
    let out = ""
    for (;;) {
      if (at >= text.length) fail("unterminated string")
      if (multi ? text.startsWith('"""', at) && text[at + 3] !== '"' : text[at] === '"') {
        at += multi ? 3 : 1
        return out
      }
      if (text[at] === "\\") {
        if (!(multi && lineEndingBackslash())) out += escaped()
        continue
      }
      if (!multi && newlineAt()) fail("unterminated string")
      out += text[at]
      at += 1
    }
  }
  const literal = () => {
    const quote = "'"
    const multi = text.startsWith(quote.repeat(3), at)
    const close = multi ? quote.repeat(3) : quote
    at += close.length
    if (multi) at += newlineAt()
    let end = text.indexOf(close, at)
    while (multi && end >= 0 && text[end + 3] === quote) end += 1
    if (end < 0) fail("unterminated string")
    const value = text.slice(at, end)
    if (!multi && /[\r\n]/.test(value)) fail("unterminated string")
    at = end + close.length
    return value
  }
  const key = () => {
    const parts = []
    for (;;) {
      space()
      if (text[at] === '"') parts.push(basic())
      else if (text[at] === "'") parts.push(literal())
      else {
        const begin = at
        while (at < text.length && BARE_KEY.test(text[at])) at += 1
        if (at === begin) fail("expected a key")
        parts.push(text.slice(begin, at))
      }
      space()
      if (text[at] !== ".") return parts
      at += 1
    }
  }
  const assign = (table, keys) => {
    space()
    if (text[at] !== "=") fail("expected =")
    at += 1
    let into = table
    for (const part of keys.slice(0, -1)) into = ownTable(into, part)
    if (Object.hasOwn(into, keys.at(-1))) fail(`${keys.join(".")} is defined twice`)
    put(into, keys.at(-1), value())
  }
  const value = () => {
    space()
    const c = text[at]
    if (c === '"') return basic()
    if (c === "'") return literal()
    if (c === "[") {
      at += 1
      const items = []
      for (;;) {
        gap()
        if (text[at] === "]") break
        items.push(value())
        gap()
        if (text[at] === ",") at += 1
        else if (text[at] !== "]") fail("expected , or ]")
      }
      at += 1
      return items
    }
    if (c === "{") {
      at += 1
      const table = Object.create(null)
      space()
      if (text[at] === "}") {
        at += 1
        return table
      }
      for (;;) {
        assign(table, key())
        space()
        if (text[at] === "}") break
        if (text[at] !== ",") fail("expected , or }")
        at += 1
      }
      at += 1
      return table
    }
    const word = /^[A-Za-z0-9_.+:-]+/.exec(text.slice(at))?.[0]
    if (!word) fail("expected a value")
    at += word.length
    if (word === "true") return true
    if (word === "false") return false
    const number = Number(word.replaceAll("_", ""))
    if (Number.isNaN(number)) fail(`unsupported value ${word}`)
    return number
  }

  const root = Object.create(null)
  let table = root
  for (;;) {
    gap()
    if (at >= text.length) return root
    if (text[at] === "[") {
      const array = text[at + 1] === "["
      at += array ? 2 : 1
      const parts = key()
      if (!text.startsWith(array ? "]]" : "]", at)) fail("expected ]")
      at += array ? 2 : 1
      table = root
      for (const part of parts.slice(0, -1)) table = ownTable(table, part)
      const last = parts.at(-1)
      if (array) {
        if (!Object.hasOwn(table, last)) put(table, last, [])
        if (!Array.isArray(table[last]))
          fail(`${parts.join(".")} is not an array of tables`)
        const entry = Object.create(null)
        table[last].push(entry)
        table = entry
      } else table = ownTable(table, last)
      endOfStatement()
      continue
    }
    assign(table, key())
    endOfStatement()
  }
}

export function codexConfigFile(env = process.env) {
  if (!env.CODEX_HOME) return {}
  const path = join(env.CODEX_HOME, "config.toml")
  if (!existsSync(path)) return {}
  return parseToml(readFileSync(path, "utf8"))
}

function helper(commandLine, args, ttlMs, env) {
  let cached = null
  let running = null
  const fresh = () => {
    running ??= (async () => {
      try {
        const { stdout } = args
          ? await run(commandLine, args, { env, timeout: 30_000 })
          : await run("sh", ["-c", commandLine], { env, timeout: 30_000 })
        const value = stdout.trim()
        if (!value) throw new Error("the credential helper printed nothing")
        cached = { value, at: Date.now() }
        return value
      } finally {
        running = null
      }
    })()
    return running
  }
  return {
    async current() {
      if (cached && Date.now() - cached.at < ttlMs) return cached.value
      return fresh()
    },
    refresh: fresh,
    last: () => cached?.value ?? null,
  }
}

export function modelEndpoint(agent, env = process.env, launch = {}) {
  if (agent === "claude") {
    const base = env.ANTHROPIC_BASE_URL
    if (!base) return null
    const command = launch.settings?.apiKeyHelper
    const ttl = Number(env.CLAUDE_CODE_API_KEY_HELPER_TTL_MS ?? DEFAULT_HELPER_TTL_MS)
    if (typeof command !== "string" || command === "") return null
    const credential = helper(command, null, ttl, env)
    return { api: "anthropic", url: `${base.replace(/\/$/, "")}/v1/messages`, credential }
  }
  if (agent === "codex") {
    const config = launch.config ?? {}
    const id = config.model_provider
    const provider = id ? config.model_providers?.[id] : null
    if (!provider?.base_url) return null
    if (provider.wire_api !== "responses")
      throw new Error(`model provider ${id} is not wire_api "responses"`)
    const auth = provider.auth
    if (!auth?.command) return null
    const credential = helper(
      auth.command,
      Array.isArray(auth.args) ? auth.args : [],
      Number(auth.refresh_interval_ms ?? DEFAULT_HELPER_TTL_MS),
      env,
    )
    return {
      api: "responses",
      url: `${provider.base_url.replace(/\/$/, "")}/responses`,
      credential,
    }
  }
  return null
}

function requestBody(api, request) {
  const tools = (request.tools ?? []).map((tool) =>
    tool === "web_search"
      ? api === "anthropic"
        ? { type: "web_search_20250305", name: "web_search", max_uses: 1 }
        : { type: "web_search" }
      : tool,
  )
  if (api === "anthropic")
    return {
      model: request.model,
      max_tokens: request.maxTokens ?? 256,
      stream: Boolean(request.stream),
      messages: [{ role: "user", content: request.text }],
      ...(tools.length ? { tools } : {}),
    }
  return {
    model: request.model,
    stream: Boolean(request.stream),
    input: [{ role: "user", content: [{ type: "input_text", text: request.text }] }],
    ...(tools.length ? { tools } : {}),
  }
}

function headers(api, credential, retry) {
  const shared = {
    "content-type": "application/json",
    "x-stainless-retry-count": String(retry),
  }
  if (api === "anthropic")
    return { ...shared, "x-api-key": credential, "anthropic-version": ANTHROPIC_VERSION }
  return { ...shared, authorization: `Bearer ${credential}` }
}

function zero() {
  return {
    input: 0,
    output: 0,
    reasoning: 0,
    cacheRead: 0,
    cacheWrite: 0,
    webSearches: 0,
  }
}

export function normalizedUsage(api, events) {
  const usage = zero()
  for (const event of events) {
    if (api === "anthropic") {
      const start = event.type === "message_start" ? event.message?.usage : null
      const own =
        event.type === "message" || (!event.type && event.usage) ? event.usage : null
      for (const shape of [start, own].filter(Boolean)) {
        usage.input = shape.input_tokens ?? usage.input
        usage.cacheRead = shape.cache_read_input_tokens ?? usage.cacheRead
        usage.cacheWrite = shape.cache_creation_input_tokens ?? usage.cacheWrite
        if (own) usage.output = shape.output_tokens ?? usage.output
        if (own)
          usage.webSearches =
            shape.server_tool_use?.web_search_requests ?? usage.webSearches
      }
      if (event.type === "message_delta" && event.usage) {
        usage.output = event.usage.output_tokens ?? usage.output
        usage.webSearches =
          event.usage.server_tool_use?.web_search_requests ?? usage.webSearches
      }
    } else {
      const shape =
        event.type === "response.completed"
          ? event.response?.usage
          : event.object === "response"
            ? event.usage
            : null
      if (!shape) continue
      usage.cacheRead = shape.input_tokens_details?.cached_tokens ?? 0
      usage.input = (shape.input_tokens ?? 0) - usage.cacheRead
      usage.output = shape.output_tokens ?? 0
      usage.reasoning = shape.output_tokens_details?.reasoning_tokens ?? 0
      const response = event.response ?? event
      usage.webSearches = (response.output ?? []).filter(
        (item) => item.type === "web_search_call",
      ).length
    }
  }
  return usage
}

function textOf(api, events) {
  if (api === "anthropic")
    return events
      .flatMap((event) =>
        event.type === "content_block_delta" && event.delta?.type === "text_delta"
          ? [event.delta.text]
          : event.type === "message" || (!event.type && Array.isArray(event.content))
            ? event.content
                .filter((part) => part.type === "text")
                .map((part) => part.text)
            : [],
      )
      .join("")
  return events
    .flatMap((event) =>
      event.type === "response.output_text.delta"
        ? [event.delta]
        : event.object === "response"
          ? (event.output ?? []).flatMap((item) =>
              (item.content ?? []).map((part) => part.text ?? ""),
            )
          : [],
    )
    .join("")
}

function parseEvents(text) {
  const events = []
  let data = []
  const dispatch = () => {
    if (data.length === 0) return
    const payload = data.join("\n")
    data = []
    if (payload !== "[DONE]") events.push(JSON.parse(payload))
  }
  for (const line of text.split(/\r\n|\r|\n/)) {
    if (line === "") {
      dispatch()
      continue
    }
    if (line.startsWith(":")) continue
    const colon = line.indexOf(":")
    const field = colon < 0 ? line : line.slice(0, colon)
    let value = colon < 0 ? "" : line.slice(colon + 1)
    if (value.startsWith(" ")) value = value.slice(1)
    if (field === "data") data.push(value)
  }
  dispatch()
  return events
}

function completed(api, events) {
  return api === "anthropic"
    ? events.some((event) => event.type === "message_stop")
    : events.some((event) => event.type === "response.completed")
}

async function once(endpoint, request, credential, retry, signal) {
  const response = await fetch(endpoint.url, {
    method: "POST",
    headers: headers(endpoint.api, credential, retry),
    body: JSON.stringify(requestBody(endpoint.api, request)),
    signal,
  })
  const providerRequestId = response.headers.get(
    endpoint.api === "anthropic" ? "request-id" : "x-request-id",
  )
  let raw = ""
  let cut = false
  try {
    raw = await response.text()
  } catch {
    cut = true
  }
  let events = []
  if (response.ok && !cut) {
    try {
      events = request.stream ? parseEvents(raw) : [JSON.parse(raw)]
    } catch {
      cut = true
    }
    if (request.stream && !completed(endpoint.api, events)) cut = true
  }
  return {
    status: response.status,
    providerRequestId,
    retryAfter: Number(response.headers.get("retry-after") ?? 0),
    events,
    cut,
  }
}

export async function callModel(endpoint, request, { signal } = {}) {
  const retries = Math.min(Math.max(Number(request.retries ?? 0), 0), MAX_RETRIES)
  const attempts = []
  let credential = await endpoint.credential.current()
  let reauthorized = false
  let forbidden = 0
  let retry = 0
  for (;;) {
    const answer = await once(endpoint, request, credential, retry, signal)
    attempts.push({ status: answer.status, providerRequestId: answer.providerRequestId })
    if (answer.status === 401 && !reauthorized) {
      reauthorized = true
      credential = await endpoint.credential.refresh()
      continue
    }
    if (answer.status === 403 && forbidden < FORBIDDEN_RETRIES[endpoint.api]) {
      forbidden += 1
      if (endpoint.api === "anthropic") credential = await endpoint.credential.refresh()
      continue
    }
    if (RETRIED.includes(answer.status) && retry < retries) {
      retry += 1
      await new Promise((resolve) =>
        setTimeout(resolve, Math.min(answer.retryAfter * 1000, MAX_RETRY_WAIT_MS)),
      )
      continue
    }
    return {
      status: answer.status,
      providerRequestId: answer.providerRequestId,
      responseId:
        answer.events.find((event) => event.id)?.id ??
        answer.events[0]?.message?.id ??
        answer.events[0]?.response?.id ??
        null,
      usage: answer.status === 200 ? normalizedUsage(endpoint.api, answer.events) : null,
      text: textOf(endpoint.api, answer.events),
      cut: answer.cut,
      complete: answer.status >= 200 && answer.status <= 299 && !answer.cut,
      attempts,
      credential: print(credential),
    }
  }
}

export function acpUsage(results) {
  const total = zero()
  for (const result of results)
    for (const key of Object.keys(total)) total[key] += result?.usage?.[key] ?? 0
  return {
    inputTokens: total.input + total.cacheRead + total.cacheWrite,
    outputTokens: total.output,
    thoughtTokens: total.reasoning,
    cachedReadTokens: total.cacheRead,
  }
}
