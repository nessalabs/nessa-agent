import { createHash, randomBytes } from "node:crypto"
import { createServer } from "node:http"
import { print } from "../../../../scripts/fixtures/scripted-agent/scripted-model.mjs"

export const FAKE_MODELS = { anthropic: "claude-fake-1", responses: "gpt-fake-1" }

const ROUTES = {
  "/v1/messages": "anthropic",
  "/anthropic/v1/messages": "anthropic",
  "/v1/responses": "responses",
  "/openai/v1/responses": "responses",
}

const REPORTS = {
  "/v1/organizations/cost_report": "anthropic",
  "/v1/organization/costs": "openai",
}

export function fingerprint(credential) {
  return credential ? print(credential) : null
}

export function seededUsage(seed, seq, api, textLength) {
  const digest = createHash("sha256")
    .update(`${seed}:${seq}:${api}:${textLength}`)
    .digest()
  const pick = (at, span) => digest.readUInt16BE(at) % span
  const input = 20 + textLength + pick(0, 200)
  const cacheRead = pick(2, 400)
  const cacheWrite = pick(4, 120)
  const output = 8 + pick(6, 90)
  const reasoning = api === "responses" ? pick(8, output) : 0
  return { input, cacheRead, cacheWrite, output, reasoning }
}

function lastUserText(api, body) {
  const items = api === "anthropic" ? body?.messages : body?.input
  if (typeof items === "string") return items
  if (!Array.isArray(items)) return ""
  for (let at = items.length - 1; at >= 0; at -= 1) {
    const item = items[at]
    if (item?.role !== "user") continue
    if (typeof item.content === "string") return item.content
    if (!Array.isArray(item.content)) continue
    return item.content
      .filter((part) => typeof part?.text === "string")
      .map((part) => part.text)
      .join("\n")
  }
  return ""
}

function credentialOf(api, headers) {
  if (api === "anthropic" && typeof headers["x-api-key"] === "string")
    return headers["x-api-key"]
  const bearer = /^Bearer\s+(.+)$/i.exec(headers.authorization ?? "")
  return bearer ? bearer[1] : null
}

function webSearches(api, body) {
  const tools = Array.isArray(body?.tools) ? body.tools : []
  return tools.filter((tool) =>
    api === "anthropic"
      ? String(tool?.type ?? "").startsWith("web_search")
      : tool?.type === "web_search" || tool?.type === "web_search_preview",
  ).length
}

function matcher(match) {
  if (typeof match === "function") return match
  const text = String(match ?? "")
  return (request) => request.text.includes(text)
}

function anthropicUsage(usage, searches) {
  return {
    start: {
      input_tokens: usage.input,
      cache_creation_input_tokens: usage.cacheWrite,
      cache_read_input_tokens: usage.cacheRead,
      cache_creation: {
        ephemeral_5m_input_tokens: usage.cacheWrite,
        ephemeral_1h_input_tokens: 0,
      },
      output_tokens: 1,
    },
    end: {
      output_tokens: usage.output,
      server_tool_use: { web_search_requests: searches },
    },
  }
}

function responsesUsage(usage) {
  const input = usage.input + usage.cacheRead
  return {
    input_tokens: input,
    input_tokens_details: { cached_tokens: usage.cacheRead },
    output_tokens: usage.output,
    output_tokens_details: { reasoning_tokens: usage.reasoning },
    total_tokens: input + usage.output,
  }
}

function toolCalls(request, reply) {
  return (reply.tools ?? []).map(({ name, input = {} }, at) => ({
    type: "tool_use",
    id: `toolu_fake_${request.seq}_${at}`,
    name,
    input,
  }))
}

function toolEvents(call, index) {
  return [
    [
      "content_block_start",
      {
        type: "content_block_start",
        index,
        content_block: { ...call, input: {} },
      },
    ],
    [
      "content_block_delta",
      {
        type: "content_block_delta",
        index,
        delta: { type: "input_json_delta", partial_json: JSON.stringify(call.input) },
      },
    ],
    ["content_block_stop", { type: "content_block_stop", index }],
  ]
}

const stopReason = (calls) => (calls.length > 0 ? "tool_use" : "end_turn")

function anthropicEvents(request, usage, reply) {
  const calls = toolCalls(request, reply)
  const shaped = anthropicUsage(usage, request.webSearches)
  const message = {
    id: request.responseId,
    type: "message",
    role: "assistant",
    model: request.model,
    content: [],
    stop_reason: null,
    stop_sequence: null,
    usage: shaped.start,
  }
  return [
    ["message_start", { type: "message_start", message }],
    [
      "content_block_start",
      {
        type: "content_block_start",
        index: 0,
        content_block: { type: "text", text: "" },
      },
    ],
    ["ping", { type: "ping" }],
    ...chunks(reply.text).map((piece) => [
      "content_block_delta",
      {
        type: "content_block_delta",
        index: 0,
        delta: { type: "text_delta", text: piece },
      },
    ]),
    ["content_block_stop", { type: "content_block_stop", index: 0 }],
    ...calls.flatMap((call, at) => toolEvents(call, at + 1)),
    [
      "message_delta",
      {
        type: "message_delta",
        delta: { stop_reason: stopReason(calls), stop_sequence: null },
        usage: shaped.end,
      },
    ],
    ["message_stop", { type: "message_stop" }],
  ]
}

function anthropicJson(request, usage, reply) {
  const calls = toolCalls(request, reply)
  const shaped = anthropicUsage(usage, request.webSearches)
  return {
    id: request.responseId,
    type: "message",
    role: "assistant",
    model: request.model,
    content: [{ type: "text", text: reply.text }, ...calls],
    stop_reason: stopReason(calls),
    stop_sequence: null,
    usage: {
      ...shaped.start,
      output_tokens: usage.output,
      server_tool_use: shaped.end.server_tool_use,
    },
  }
}

function responsesOutput(request, text) {
  const searches = Array.from({ length: request.webSearches }, (_, at) => ({
    type: "web_search_call",
    id: `ws_${request.seq}_${at}`,
    status: "completed",
  }))
  const message = {
    type: "message",
    id: `msg_${request.responseId}`,
    status: "completed",
    role: "assistant",
    content: [{ type: "output_text", text, annotations: [] }],
  }
  return [...searches, message]
}

function responsesBody(request, usage, text, status) {
  return {
    id: request.responseId,
    object: "response",
    created_at: Math.floor(Date.now() / 1000),
    status,
    model: request.model,
    output: status === "completed" ? responsesOutput(request, text) : [],
    usage: status === "completed" ? responsesUsage(usage) : null,
  }
}

function responsesEvents(request, usage, text) {
  const output = responsesOutput(request, text)
  const messageAt = output.length - 1
  const message = output[messageAt]
  const itemId = message.id
  const events = [
    [
      "response.created",
      { response: responsesBody(request, usage, text, "in_progress") },
    ],
    ...output.slice(0, messageAt).flatMap((item, at) => [
      [
        "response.output_item.added",
        { output_index: at, item: { ...item, status: "in_progress" } },
      ],
      ["response.output_item.done", { output_index: at, item }],
    ]),
    [
      "response.output_item.added",
      {
        output_index: messageAt,
        item: { ...message, status: "in_progress", content: [] },
      },
    ],
    [
      "response.content_part.added",
      {
        item_id: itemId,
        output_index: messageAt,
        content_index: 0,
        part: { type: "output_text", text: "", annotations: [] },
      },
    ],
    ...chunks(text).map((delta) => [
      "response.output_text.delta",
      { item_id: itemId, output_index: messageAt, content_index: 0, delta },
    ]),
    [
      "response.output_text.done",
      { item_id: itemId, output_index: messageAt, content_index: 0, text },
    ],
    [
      "response.content_part.done",
      {
        item_id: itemId,
        output_index: messageAt,
        content_index: 0,
        part: message.content[0],
      },
    ],
    ["response.output_item.done", { output_index: messageAt, item: message }],
    [
      "response.completed",
      { response: responsesBody(request, usage, text, "completed") },
    ],
  ]
  return events.map(([type, data], sequence) => [
    type,
    { type, sequence_number: sequence, ...data },
  ])
}

function chunks(text) {
  const words = text.split(/(?<= )/)
  return words.length ? words : [""]
}

function errorBody(api, status) {
  const type =
    status === 401
      ? "authentication_error"
      : status === 403
        ? "permission_error"
        : status === 429
          ? "rate_limit_error"
          : status === 529
            ? "overloaded_error"
            : "api_error"
  if (api === "anthropic")
    return { type: "error", error: { type, message: `fake ${status}` } }
  return { error: { type, code: type, message: `fake ${status}`, param: null } }
}

export async function startFakeModelProvider({
  seed = 1,
  port = 0,
  reply = (text) => `fake reply to: ${text}`,
} = {}) {
  const keys = new Map()
  const reportedCosts = new Map()
  const seen = []
  const failures = []
  const cuts = []
  const holds = []
  const overrides = []
  const sockets = new Set()
  let sequence = 0

  function take(list, request) {
    const at = list.findIndex((entry) => entry.times > 0 && entry.match(request))
    if (at < 0) return null
    const entry = list[at]
    entry.times -= 1
    return entry
  }

  function costReport(api, url) {
    const empty = { data: [], has_more: false, next_page: null }
    if (api === "anthropic") {
      const from = url.searchParams.get("starting_at") ?? ""
      const day = from.slice(0, 10)
      const results = []
      for (const [scope, days] of reportedCosts.get(api) ?? []) {
        results.push({
          amount: days[day] ?? "0",
          currency: "USD",
          workspace_id: scope === "" ? null : scope,
          description: null,
        })
      }
      if (!results.length) return empty
      return {
        data: [
          { starting_at: from, ending_at: url.searchParams.get("ending_at"), results },
        ],
        has_more: false,
        next_page: null,
      }
    }
    const start = Number(url.searchParams.get("start_time"))
    const day = new Date(start * 1000).toISOString().slice(0, 10)
    const days = (reportedCosts.get(api) ?? new Map()).get(
      url.searchParams.get("project_ids") ?? "",
    )
    if (!days) return empty
    return {
      object: "page",
      data: [
        {
          object: "bucket",
          start_time: start,
          end_time: Number(url.searchParams.get("end_time")),
          results: [
            {
              object: "organization.costs.result",
              amount: { value: Number(days[day] ?? 0), currency: "usd" },
            },
          ],
        },
      ],
      has_more: false,
      next_page: null,
    }
  }

  function finish(record, status, extra = {}) {
    Object.assign(record, { status }, extra)
  }

  async function answer(req, res) {
    const url = new URL(req.url ?? "/", "http://fake")
    const api = req.method === "POST" ? ROUTES[url.pathname] : undefined
    const requestIdHeader = api === "anthropic" ? "request-id" : "x-request-id"
    if (
      req.method === "GET" &&
      (url.pathname === "/v1/models" || url.pathname === "/openai/v1/models")
    ) {
      const api =
        url.pathname === "/v1/models" && req.headers["x-api-key"] ? "anthropic" : "openai"
      const presented = credentialOf(api, req.headers)
      if (presented && keys.get(presented)?.revoked) {
        res.writeHead(401, { "content-type": "application/json" })
        res.end(JSON.stringify(errorBody(api, 401)))
        return
      }
      res.writeHead(200, { "content-type": "application/json" })
      res.end(
        JSON.stringify({
          data: Object.values(FAKE_MODELS).map((id) => ({
            id,
            type: "model",
            object: "model",
          })),
        }),
      )
      return
    }
    const report = req.method === "GET" ? REPORTS[url.pathname] : undefined
    if (report) {
      const presented = credentialOf(report, req.headers)
      const known = presented && keys.has(presented) && !keys.get(presented).revoked
      res.writeHead(known ? 200 : 401, { "content-type": "application/json" })
      res.end(JSON.stringify(known ? costReport(report, url) : errorBody(report, 401)))
      return
    }
    const raw = await new Promise((resolve, reject) => {
      const parts = []
      req.on("data", (part) => parts.push(part))
      req.on("end", () => resolve(Buffer.concat(parts).toString("utf8")))
      req.on("error", reject)
    })
    if (!api) {
      seen.push({
        seq: ++sequence,
        at: Date.now(),
        method: req.method,
        path: url.pathname,
        status: 404,
      })
      res.writeHead(404, { "content-type": "application/json" })
      res.end(
        JSON.stringify({
          error: { type: "not_found_error", message: `no route ${url.pathname}` },
        }),
      )
      return
    }
    let body
    try {
      body = raw ? JSON.parse(raw) : {}
    } catch {
      body = null
    }
    const seq = ++sequence
    const credential = credentialOf(api, req.headers)
    const account =
      credential && keys.has(credential) && !keys.get(credential).revoked
        ? keys.get(credential).account
        : null
    const text = lastUserText(api, body)
    const record = {
      seq,
      at: Date.now(),
      api,
      method: req.method,
      path: url.pathname,
      headers: {
        authorization: req.headers.authorization ?? null,
        "x-api-key": req.headers["x-api-key"] ?? null,
        "anthropic-version": req.headers["anthropic-version"] ?? null,
        "x-stainless-retry-count": req.headers["x-stainless-retry-count"] ?? null,
      },
      body,
      text,
      account,
      credential: credential === null ? "none" : account ? "known" : "unknown",
      fingerprint: fingerprint(credential),
      model: body?.model ?? null,
      stream: body?.stream === true,
      retryCount: Number(req.headers["x-stainless-retry-count"] ?? 0),
      webSearches: webSearches(api, body),
      providerRequestId: `req_fake_${seq}`,
      responseId: api === "anthropic" ? `msg_fake_${seq}` : `resp_fake_${seq}`,
      status: null,
      usage: null,
      fees: { webSearches: 0 },
      cut: false,
      matched: null,
    }
    seen.push(record)
    const headers = { [requestIdHeader]: record.providerRequestId }

    if (body === null) {
      finish(record, 400)
      res.writeHead(400, { ...headers, "content-type": "application/json" })
      res.end(JSON.stringify(errorBody(api, 400)))
      return
    }
    const hold = take(holds, record)
    if (hold) {
      record.matched = "hold"
      hold.arrived(record)
      await hold.released
    }
    if (record.credential !== "known") {
      finish(record, 401)
      res.writeHead(401, { ...headers, "content-type": "application/json" })
      res.end(JSON.stringify(errorBody(api, 401)))
      return
    }
    const failure = take(failures, record)
    if (failure) {
      record.matched = "fail"
      finish(record, failure.status)
      const failHeaders = { ...headers, "content-type": "application/json" }
      if (failure.status === 429) {
        failHeaders["retry-after"] = String(failure.retryAfterSeconds)
        failHeaders["anthropic-ratelimit-requests-remaining"] = "0"
      }
      res.writeHead(failure.status, failHeaders)
      res.end(JSON.stringify(errorBody(api, failure.status)))
      return
    }
    const base = seededUsage(seed, seq, api, text.length)
    const override = overrides.find((entry) => entry.match(record))
    const usage = { ...base, ...(override?.usage ?? {}) }
    const answered = reply(text, record)
    const said = typeof answered === "string" ? { text: answered } : answered
    const cut = record.stream ? take(cuts, record) : null
    record.usage = usage
    record.fees = { webSearches: record.webSearches }
    if (!record.stream) {
      finish(record, 200)
      res.writeHead(200, { ...headers, "content-type": "application/json" })
      const payload =
        api === "anthropic"
          ? anthropicJson(record, usage, said)
          : responsesBody(record, usage, said.text, "completed")
      res.end(JSON.stringify(payload))
      return
    }
    const events =
      api === "anthropic"
        ? anthropicEvents(record, usage, said)
        : responsesEvents(record, usage, said.text)
    res.writeHead(200, {
      ...headers,
      "content-type": "text/event-stream",
      "cache-control": "no-cache",
      connection: "keep-alive",
    })
    const limit = cut ? Math.min(cut.afterEvents, events.length - 1) : events.length
    for (const [event, data] of events.slice(0, limit)) {
      res.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
    }
    if (cut) {
      record.matched = "cut"
      finish(record, 200, { cut: true })
      await new Promise((resolve) => res.write("", resolve))
      res.socket?.destroy()
      return
    }
    finish(record, 200)
    res.end()
  }

  const server = createServer((req, res) => {
    answer(req, res).catch((error) => {
      if (!res.headersSent) res.writeHead(500, { "content-type": "application/json" })
      res.end(
        JSON.stringify({
          error: { type: "fake_failure", message: String(error?.message ?? error) },
        }),
      )
    })
  })
  server.on("connection", (socket) => {
    sockets.add(socket)
    socket.on("close", () => sockets.delete(socket))
  })
  await new Promise((resolve, reject) => {
    server.once("error", reject)
    server.listen(port, "127.0.0.1", resolve)
  })
  const url = `http://127.0.0.1:${server.address().port}`

  return {
    url,
    anthropicBaseUrl: `${url}/anthropic`,
    openaiBaseUrl: `${url}/openai/v1`,
    key(account, key = `sk-fake-${account}-${randomBytes(6).toString("hex")}`) {
      keys.set(key, { account, revoked: false })
      return key
    },
    accountOf(key) {
      const entry = keys.get(key)
      return entry && !entry.revoked ? entry.account : null
    },
    revoke(key) {
      const entry = keys.get(key)
      if (entry) entry.revoked = true
    },
    seen() {
      return seen.map((record) => ({ ...record }))
    },
    fail(match, { status, times = 1, retryAfterSeconds = 1 } = {}) {
      if (![401, 403, 429, 500, 529].includes(status))
        throw new Error(`fail: unsupported status ${status}`)
      failures.push({ match: matcher(match), status, times, retryAfterSeconds })
    },
    cut(match, { afterEvents = 2, times = 1 } = {}) {
      cuts.push({ match: matcher(match), afterEvents, times })
    },
    hold(match) {
      let arrived
      let release
      const reached = new Promise((resolve) => {
        arrived = resolve
      })
      const released = new Promise((resolve) => {
        release = resolve
      })
      holds.push({ match: matcher(match), times: 1, arrived, released, release })
      return { reached, release: () => release() }
    },
    reportCosts(api, scope, days) {
      if (!["anthropic", "openai"].includes(api))
        throw new Error(`reportCosts: unknown provider ${api}`)
      if (!reportedCosts.has(api)) reportedCosts.set(api, new Map())
      reportedCosts.get(api).set(scope, { ...days })
    },
    usage(match, partial) {
      overrides.unshift({ match: matcher(match), usage: partial })
    },
    async close() {
      for (const hold of holds) {
        hold.arrived(null)
        hold.release()
      }
      for (const socket of sockets) socket.destroy()
      await new Promise((resolve) => server.close(() => resolve()))
    },
  }
}
