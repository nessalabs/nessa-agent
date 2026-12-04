import { execFile } from "node:child_process"
import { createHash } from "node:crypto"
import { promisify } from "node:util"

const run = promisify(execFile)

export const ANTHROPIC_VERSION = "2023-06-01"
export const DEFAULT_HELPER_TTL_MS = 300_000
export const RETRIED = [429, 500, 529]
export const MAX_RETRIES = 3
export const MAX_RETRY_WAIT_MS = 2_000

export function print(secret) {
  return secret ? createHash("sha256").update(secret).digest("hex").slice(0, 16) : "none"
}

function json(text) {
  try {
    return { value: JSON.parse(text) }
  } catch {
    return null
  }
}

function tomlValue(text) {
  const trimmed = text.trim()
  const direct = json(trimmed)
  if (direct) return direct.value
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    const inline = json(
      trimmed
        .replace(/'([^']*)'/g, (_, inner) => JSON.stringify(inner))
        .replace(
          /([{,]\s*)([A-Za-z0-9_.-]+)\s*=/g,
          (_, before, key) => `${before}${JSON.stringify(key)}:`,
        ),
    )
    if (inline) return inline.value
  }
  if (/^'.*'$/.test(trimmed)) return trimmed.slice(1, -1)
  return trimmed
}

function setPath(target, dotted, value) {
  const keys = dotted.split(".")
  let at = target
  for (const key of keys.slice(0, -1)) {
    if (typeof at[key] !== "object" || at[key] === null) at[key] = {}
    at = at[key]
  }
  at[keys.at(-1)] = value
}

export function codexConfig(env = process.env, overrides = []) {
  let config = {}
  if (typeof env.CODEX_CONFIG === "string" && env.CODEX_CONFIG.trim() !== "") {
    const parsed = JSON.parse(env.CODEX_CONFIG)
    if (parsed && typeof parsed === "object") config = parsed
  }
  for (const pair of overrides) {
    const equals = pair.indexOf("=")
    if (equals <= 0) throw new Error(`a -c override is key=value: ${pair}`)
    setPath(config, pair.slice(0, equals).trim(), tomlValue(pair.slice(equals + 1)))
  }
  return config
}

function helper(commandLine, args, ttlMs, env) {
  let cached = null
  const fresh = async () => {
    const { stdout } = args
      ? await run(commandLine, args, { env, timeout: 30_000 })
      : await run("sh", ["-c", commandLine], { env, timeout: 30_000 })
    const value = stdout.trim()
    if (!value) throw new Error("the credential helper printed nothing")
    cached = { value, at: Date.now() }
    return value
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

function fixed(value) {
  return { current: async () => value, refresh: async () => value, last: () => value }
}

export function modelEndpoint(agent, env = process.env, launch = {}) {
  if (agent === "claude") {
    const base = env.ANTHROPIC_BASE_URL
    if (!base) return null
    const command = launch.settings?.apiKeyHelper
    const ttl = Number(env.CLAUDE_CODE_API_KEY_HELPER_TTL_MS ?? DEFAULT_HELPER_TTL_MS)
    const credential =
      typeof command === "string" && command !== ""
        ? helper(command, null, ttl, env)
        : env.ANTHROPIC_API_KEY
          ? fixed(env.ANTHROPIC_API_KEY)
          : null
    if (!credential) return null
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
    const credential = auth?.command
      ? helper(
          auth.command,
          Array.isArray(auth.args) ? auth.args : [],
          Number(auth.refresh_interval_ms ?? DEFAULT_HELPER_TTL_MS),
          env,
        )
      : provider.env_key && env[provider.env_key]
        ? fixed(env[provider.env_key])
        : null
    if (!credential) return null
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
  return text
    .split(/\n\n+/)
    .map((block) => /^data: (.+)$/m.exec(block)?.[1])
    .filter((data) => data && data !== "[DONE]")
    .map((data) => JSON.parse(data))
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
  if (response.ok) {
    events = request.stream ? parseEvents(raw) : [JSON.parse(raw)]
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
  let retry = 0
  for (;;) {
    const answer = await once(endpoint, request, credential, retry, signal)
    attempts.push({ status: answer.status, providerRequestId: answer.providerRequestId })
    if (answer.status === 401 && !reauthorized) {
      reauthorized = true
      credential = await endpoint.credential.refresh()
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
