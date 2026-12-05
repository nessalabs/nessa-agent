import assert from "node:assert/strict"
import { spawn } from "node:child_process"
import { createServer } from "node:http"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { createInterface } from "node:readline"
import { after, test } from "node:test"
import { fileURLToPath } from "node:url"

import {
  FAKE_MODELS,
  fingerprint,
  startFakeModelProvider,
} from "../../verification/desktop/scripts/lib/fake-model-provider.mjs"
import {
  acpUsage,
  callModel,
  codexConfigFile,
  parseToml,
  modelEndpoint,
  print,
} from "./scripted-model.mjs"

const here = dirname(fileURLToPath(import.meta.url))
const started = []
after(() => {
  for (const child of started) if (child.exitCode === null) child.kill("SIGKILL")
})

function helperScript(t, key) {
  const root = mkdtempSync(join(tmpdir(), "scripted-model-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const counter = join(root, "count")
  writeFileSync(counter, "")
  const script = join(root, "helper.sh")
  writeFileSync(script, `#!/bin/sh\necho x >> ${counter}\necho ${key}\n`, { mode: 0o755 })
  return {
    root,
    script,
    runs: () => readFileSync(counter, "utf8").split("\n").filter(Boolean).length,
  }
}

async function provider(t) {
  const fake = await startFakeModelProvider({ seed: 5 })
  t.after(() => fake.close())
  return fake
}

test("claude reads ANTHROPIC_BASE_URL and the apiKeyHelper from the session settings", async (t) => {
  const fake = await provider(t)
  const key = fake.key("red")
  const helper = helperScript(t, key)
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: fake.anthropicBaseUrl },
    { settings: { apiKeyHelper: helper.script } },
  )
  const result = await callModel(endpoint, {
    model: FAKE_MODELS.anthropic,
    text: "hello",
    stream: true,
  })
  assert.equal(result.status, 200)
  assert.equal(result.providerRequestId, "req_fake_1")
  assert.equal(result.credential, print(key))
  const [seen] = fake.seen()
  assert.equal(seen.path, "/anthropic/v1/messages")
  assert.equal(seen.fingerprint, fingerprint(key))
  assert.equal(result.usage.input, seen.usage.input)
  assert.equal(result.usage.output, seen.usage.output)
  assert.equal(result.text, "fake reply to: hello")
  assert.equal(helper.runs(), 1)
})

test("a 401 re-runs the helper once; a 403 is retried as the pinned agents do", async (t) => {
  const fake = await provider(t)
  const key = fake.key("red")
  const helper = helperScript(t, key)
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: fake.anthropicBaseUrl },
    { settings: { apiKeyHelper: helper.script } },
  )
  fake.fail("", { status: 401 })
  const first = await callModel(endpoint, { model: FAKE_MODELS.anthropic, text: "a" })
  assert.equal(first.status, 200)
  assert.deepEqual(
    first.attempts.map((attempt) => attempt.status),
    [401, 200],
  )
  assert.equal(helper.runs(), 2)
  fake.fail("", { status: 403, times: 20 })
  const denied = await callModel(endpoint, {
    model: FAKE_MODELS.anthropic,
    text: "b",
    retries: 3,
  })
  assert.equal(denied.status, 403)
  assert.equal(denied.attempts.length, 11)
  assert.equal(helper.runs(), 12)
  assert.equal(denied.usage, null)
})

function codexHome(t, fake, script) {
  const home = mkdtempSync(join(tmpdir(), "scripted-codex-home-"))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  writeFileSync(
    join(home, "config.toml"),
    [
      'model_provider = "nessa"',
      "",
      "[model_providers.nessa]",
      'name = "Nessa"',
      `base_url = "${fake.openaiBaseUrl}"`,
      'wire_api = "responses"',
      "requires_openai_auth = false",
      "",
      "[model_providers.nessa.auth]",
      `command = "${script}"`,
      'args = ["openai"]',
      "refresh_interval_ms = 5000",
      "",
    ].join("\n"),
  )
  return home
}

test("429, 500 and 529 retry up to the asked number, each a new upstream request", async (t) => {
  const fake = await provider(t)
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: fake.url },
    { settings: { apiKeyHelper: helperScript(t, fake.key("red")).script } },
  )
  fake.fail("", { status: 429, retryAfterSeconds: 0 })
  fake.fail("", { status: 500 })
  const result = await callModel(endpoint, {
    model: FAKE_MODELS.anthropic,
    text: "r",
    retries: 2,
  })
  assert.deepEqual(
    result.attempts.map((attempt) => attempt.status),
    [429, 500, 200],
  )
  assert.deepEqual(
    fake.seen().map((record) => record.retryCount),
    [0, 1, 2],
  )
  assert.equal(
    new Set(result.attempts.map((attempt) => attempt.providerRequestId)).size,
    3,
  )
  fake.fail("", { status: 529, times: 2 })
  const exhausted = await callModel(endpoint, {
    model: FAKE_MODELS.anthropic,
    text: "r",
    retries: 1,
  })
  assert.equal(exhausted.status, 529)
})

test("a cut stream is reported cut", async (t) => {
  const fake = await provider(t)
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: fake.url },
    { settings: { apiKeyHelper: helperScript(t, fake.key("red")).script } },
  )
  fake.cut("", { afterEvents: 2 })
  const result = await callModel(endpoint, {
    model: FAKE_MODELS.anthropic,
    text: "c",
    stream: true,
  })
  assert.equal(result.cut, true)
  assert.equal(result.complete, false)
})

test("a model step whose answer was cut off fails the turn unless it keeps errors", async () => {
  const { runSteps } = await import("./scripted-scenario.mjs")
  const step = (keepErrors) => ({
    do: "model",
    calls: 1,
    retries: 0,
    tools: [],
    parallel: false,
    stream: true,
    say: false,
    keepErrors,
    text: "x",
    ...(keepErrors ? { save: "r" } : {}),
  })
  const ctx = () => ({
    agent: "claude",
    cancelled: () => false,
    update: () => {},
    messageId: () => "m",
    saved: new Map(),
    model: async () => ({
      status: 200,
      usage: null,
      text: "par",
      cut: true,
      complete: false,
    }),
  })
  assert.deepEqual(await runSteps([step(false), { do: "end" }], ctx()), {
    fail: "the model's 200 answer was cut off",
  })
  const kept = await runSteps([step(true), { do: "end" }], ctx())
  assert.equal(kept.stopReason, "end_turn")
})

test("codex reads the provider from $CODEX_HOME/config.toml, with its auth command; a 403 is retried five times without the helper", async (t) => {
  const fake = await provider(t)
  const key = fake.key("org")
  const helper = helperScript(t, key)
  const config = codexConfigFile({ CODEX_HOME: codexHome(t, fake, helper.script) })
  const endpoint = modelEndpoint("codex", {}, { config })
  const result = await callModel(endpoint, {
    model: FAKE_MODELS.responses,
    text: "plan",
    stream: true,
    tools: ["web_search"],
  })
  assert.equal(result.status, 200)
  const [seen] = fake.seen()
  assert.equal(seen.path, "/openai/v1/responses")
  assert.equal(seen.headers.authorization, `Bearer ${key}`)
  assert.equal(result.usage.webSearches, 1)
  assert.equal(result.usage.cacheRead, seen.usage.cacheRead)
  assert.equal(result.usage.input, seen.usage.input)
  assert.equal(result.usage.reasoning, seen.usage.reasoning)
  fake.fail("", { status: 403, times: 20 })
  const denied = await callModel(endpoint, { model: FAKE_MODELS.responses, text: "no" })
  assert.equal(denied.attempts.length, 6)
  assert.equal(helper.runs(), 1)
})

test("parseToml reads the launcher's config.toml shapes", () => {
  assert.deepEqual(
    plain(
      parseToml(
        '# c\nmodel_provider = "nessa"\n[model_providers.nessa]\nbase_url = "http://x"\nn = 5\nok = false\n[model_providers.nessa.auth]\nargs = ["openai"]\n',
      ),
    ),
    {
      model_provider: "nessa",
      model_providers: {
        nessa: { base_url: "http://x", n: 5, ok: false, auth: { args: ["openai"] } },
      },
    },
  )
  assert.deepEqual(
    plain(
      parseToml(
        'base_url = "http://127.0.0.1:9/v1" # local egress\nname = \'a # b\' # c\nenv = { "K" = "v#1", n = 2 } # t\n[t] # h\nx = [1, "y"] # z\n',
      ),
    ),
    {
      base_url: "http://127.0.0.1:9/v1",
      name: "a # b",
      env: { K: "v#1", n: 2 },
      t: { x: [1, "y"] },
    },
  )
  assert.deepEqual(plain(parseToml('a = "x" # c\r\n\r\n[t]\r\nb = 1\r\n')), {
    a: "x",
    t: { b: 1 },
  })
  for (const bad of ["nonsense", 'a = "open', "a = 1 2", "a = what", "[t"])
    assert.throws(() => parseToml(bad), /config\.toml/)
  assert.deepEqual(codexConfigFile({}), {})
})

test("parseToml reads a whole config.toml as tomllib does: multi-line arrays and strings, escapes, arrays of tables", () => {
  const read = (name) => readFileSync(join(here, "fixtures", name), "utf8")
  assert.deepEqual(
    plain(parseToml(read("codex-config.toml"))),
    JSON.parse(read("codex-config.expected.json")),
  )
  assert.equal(parseToml('a = "\\x41\\e"\n').a, "A\x1b")
  for (const bad of ["a = 1\na = 2\n", 'a = "x\ny"\n', "a = [1,\n", 'a = "\\q"\n'])
    assert.throws(() => parseToml(bad), /config\.toml/)
})

test("parseToml makes only own, prototype-free tables", () => {
  const config = parseToml(
    '[model_providers.__proto__]\nbase_url = "http://localhost:1"\n[t]\na.__proto__.b = 1\n',
  )
  assert.equal({}.base_url, undefined)
  assert.equal({}.b, undefined)
  assert.equal(Object.getPrototypeOf(config), null)
  assert.equal(config.model_providers.__proto__.base_url, "http://localhost:1")
  assert.throws(() => parseToml("a = 1\n[a]\n"), /config\.toml: a is not a table/)
})

const plain = (value) => JSON.parse(JSON.stringify(value))

test("parallel calls share one helper run", async (t) => {
  const fake = await provider(t)
  const helper = helperScript(t, fake.key("red"))
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: fake.url },
    { settings: { apiKeyHelper: helper.script } },
  )
  await Promise.all(
    [1, 2, 3, 4].map(() =>
      callModel(endpoint, { model: FAKE_MODELS.anthropic, text: "p" }),
    ),
  )
  assert.equal(helper.runs(), 1)
})

test("no base URL or no credential means no endpoint, and a codex provider must speak responses", () => {
  assert.equal(modelEndpoint("claude", {}), null)
  assert.equal(modelEndpoint("claude", { ANTHROPIC_BASE_URL: "http://x" }), null)
  assert.equal(
    modelEndpoint("claude", {
      ANTHROPIC_BASE_URL: "http://x",
      ANTHROPIC_API_KEY: "leaked",
    }),
    null,
  )
  assert.equal(
    modelEndpoint(
      "codex",
      { OPENAI_API_KEY: "leaked" },
      {
        config: {
          model_provider: "p",
          model_providers: {
            p: { base_url: "http://x", wire_api: "responses", env_key: "OPENAI_API_KEY" },
          },
        },
      },
    ),
    null,
  )
  assert.equal(modelEndpoint("codex", {}, { config: {} }), null)
  assert.equal(
    modelEndpoint("opencode", { ANTHROPIC_BASE_URL: "http://x", ANTHROPIC_API_KEY: "k" }),
    null,
  )
  assert.throws(
    () =>
      modelEndpoint(
        "codex",
        {},
        {
          config: {
            model_provider: "p",
            model_providers: { p: { base_url: "http://x", wire_api: "chat" } },
          },
        },
      ),
    /responses/,
  )
})

test("acpUsage sums the provider usage of a turn", () => {
  const usage = acpUsage([
    {
      usage: {
        input: 10,
        output: 5,
        reasoning: 1,
        cacheRead: 3,
        cacheWrite: 2,
        webSearches: 0,
      },
    },
    { usage: null },
    {
      usage: {
        input: 1,
        output: 1,
        reasoning: 0,
        cacheRead: 0,
        cacheWrite: 0,
        webSearches: 1,
      },
    },
  ])
  assert.deepEqual(usage, {
    inputTokens: 16,
    outputTokens: 6,
    thoughtTokens: 1,
    cachedReadTokens: 3,
  })
})

function startAgent(agent, scenario, env, extra = []) {
  const child = spawn(
    process.execPath,
    [join(here, "scripted-agent.mjs"), agent, "--scenario", scenario, ...extra],
    {
      env: { ...process.env, ...env },
      stdio: ["pipe", "pipe", "inherit"],
    },
  )
  started.push(child)
  const notes = []
  const waiting = new Map()
  createInterface({ input: child.stdout }).on("line", (line) => {
    const message = JSON.parse(line)
    if (message.id === undefined) return notes.push(message)
    waiting.get(message.id)?.({ ...message, notes: notes.splice(0) })
  })
  let next = 1
  return {
    child,
    request: (method, params) =>
      new Promise((done, fail) => {
        const id = next++
        const timer = setTimeout(() => fail(new Error(`no answer to ${method}`)), 20_000)
        waiting.set(id, (answer) => {
          clearTimeout(timer)
          done(answer)
        })
        child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`)
      }),
  }
}

function scenarioFile(t, steps) {
  const root = mkdtempSync(join(tmpdir(), "scripted-model-agent-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const path = join(root, "scenario.json")
  writeFileSync(path, JSON.stringify({ turns: [{ steps }] }))
  return { root, path }
}

test("a scripted claude turn's model step reaches the provider through the session's apiKeyHelper", async (t) => {
  const fake = await provider(t)
  const key = fake.key("red")
  const helper = helperScript(t, key)
  const { root, path } = scenarioFile(t, [
    { do: "model", calls: 2, parallel: true, stream: true, say: true, save: "calls" },
    { do: "model", stream: true, save: "last" },
    { do: "text", chunks: ["seen ${last.credential}"] },
  ])
  const agent = startAgent("claude", path, { ANTHROPIC_BASE_URL: fake.anthropicBaseUrl })
  await agent.request("initialize", { protocolVersion: 1, clientCapabilities: {} })
  const opened = await agent.request("session/new", {
    cwd: root,
    mcpServers: [],
    _meta: {
      claudeCode: {
        options: {
          model: FAKE_MODELS.anthropic,
          settings: { apiKeyHelper: helper.script },
        },
      },
    },
  })
  const { sessionId } = opened.result
  const answer = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "go" }],
  })
  assert.equal(answer.result.stopReason, "end_turn")
  const seen = fake.seen()
  assert.equal(seen.length, 3)
  assert.ok(seen.every((record) => record.account === "red" && record.status === 200))
  const usage = acpUsage(seen.map((record) => ({ usage: record.usage })))
  assert.deepEqual(answer.result.usage, usage)
  const said = answer.notes
    .map((note) => note.params?.update)
    .filter((update) => update?.sessionUpdate === "agent_message_chunk")
    .map((update) => update.content.text)
  assert.equal(said.filter((each) => each === "fake reply to: go").length, 2)
  assert.ok(said.includes(`seen ${print(key)}`))
  agent.child.kill()
})

test("a scripted codex turn reads $CODEX_HOME/config.toml, and a refused call fails the turn", async (t) => {
  const fake = await provider(t)
  const key = fake.key("org")
  const helper = helperScript(t, key)
  const { root, path } = scenarioFile(t, [{ do: "model" }])
  const agent = startAgent("codex", path, {
    CODEX_CONFIG: JSON.stringify({ model: FAKE_MODELS.responses }),
    CODEX_HOME: codexHome(t, fake, helper.script),
  })
  await agent.request("initialize", { protocolVersion: 1, clientCapabilities: {} })
  const { sessionId } = (
    await agent.request("session/new", { cwd: root, mcpServers: [] })
  ).result
  const ok = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "one" }],
  })
  assert.equal(ok.result.stopReason, "end_turn")
  assert.equal(fake.seen()[0].path, "/openai/v1/responses")
  fake.fail("", { status: 403, times: 6 })
  const refused = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "two" }],
  })
  assert.ok(refused.error)
  assert.match(refused.error.message, /403/)
  agent.child.kill()
})

test("codex reads config.toml only when a model step runs: a file it cannot read fails that step, not the agent", async (t) => {
  const home = mkdtempSync(join(tmpdir(), "scripted-model-bad-home-"))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  writeFileSync(join(home, "config.toml"), "this is not toml\n")
  const { root, path } = scenarioFile(t, [{ do: "model" }])
  const agent = startAgent("codex", path, {
    CODEX_CONFIG: JSON.stringify({ model: FAKE_MODELS.responses }),
    CODEX_HOME: home,
  })
  await agent.request("initialize", { protocolVersion: 1, clientCapabilities: {} })
  const { sessionId } = (
    await agent.request("session/new", { cwd: root, mcpServers: [] })
  ).result
  const answer = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "x" }],
  })
  assert.match(answer.error.message, /config\.toml/)
  agent.child.kill()
})

test("a model step with no endpoint in the launch fails the turn", async (t) => {
  const { root, path } = scenarioFile(t, [{ do: "model" }])
  const agent = startAgent("claude", path, {
    ANTHROPIC_BASE_URL: "",
    ANTHROPIC_API_KEY: "",
  })
  await agent.request("initialize", { protocolVersion: 1, clientCapabilities: {} })
  const { sessionId } = (
    await agent.request("session/new", {
      cwd: root,
      mcpServers: [],
      _meta: { claudeCode: { options: { model: FAKE_MODELS.anthropic } } },
    })
  ).result
  const answer = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "x" }],
  })
  assert.match(answer.error.message, /no model endpoint/)
  agent.child.kill()
})

test("cancelling a turn aborts its held model call", async (t) => {
  const fake = await provider(t)
  const key = fake.key("red")
  const helper = helperScript(t, key)
  const { root, path } = scenarioFile(t, [{ do: "model", stream: true }])
  const agent = startAgent("claude", path, { ANTHROPIC_BASE_URL: fake.anthropicBaseUrl })
  await agent.request("initialize", { protocolVersion: 1, clientCapabilities: {} })
  const { sessionId } = (
    await agent.request("session/new", {
      cwd: root,
      mcpServers: [],
      _meta: {
        claudeCode: {
          options: {
            model: FAKE_MODELS.anthropic,
            settings: { apiKeyHelper: helper.script },
          },
        },
      },
    })
  ).result
  const held = fake.hold("")
  const answer = agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "wait" }],
  })
  await held.reached
  agent.child.stdin.write(
    `${JSON.stringify({ jsonrpc: "2.0", method: "session/cancel", params: { sessionId } })}\n`,
  )
  const settled = await answer
  assert.equal(settled.result.stopReason, "cancelled")
  held.release()
  agent.child.kill()
})

test("a cut non-streaming body is reported cut, not thrown", async (t) => {
  const { createServer } = await import("node:http")
  const server = createServer((request, response) => {
    response.writeHead(200, {
      "content-type": "application/json",
      "content-length": "100",
    })
    response.write('{"id": "msg_')
    setTimeout(() => response.socket.destroy(), 20)
  })
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
  t.after(() => new Promise((resolve) => server.close(resolve)))
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: `http://127.0.0.1:${server.address().port}` },
    { settings: { apiKeyHelper: helperScript(t, "k").script } },
  )
  const result = await callModel(endpoint, { model: FAKE_MODELS.anthropic, text: "x" })
  assert.equal(result.status, 200)
  assert.equal(result.cut, true)
  assert.equal(result.usage.input, 0)
})

test("a model step's usage reaches the prompt result through a plain end step", async () => {
  const { runSteps } = await import("./scripted-scenario.mjs")
  const usage = {
    input: 5,
    output: 7,
    reasoning: 0,
    cacheRead: 0,
    cacheWrite: 0,
    webSearches: 0,
  }
  const ctx = {
    agent: "claude",
    cancelled: () => false,
    update: () => {},
    messageId: () => "m",
    saved: new Map([["prompt", { text: "x" }]]),
    model: async () => ({
      status: 200,
      usage,
      text: "",
      credential: "none",
      complete: true,
    }),
  }
  const outcome = await runSteps(
    [
      {
        do: "model",
        calls: 1,
        retries: 0,
        tools: [],
        parallel: false,
        stream: false,
        say: false,
        keepErrors: false,
        text: "x",
      },
      { do: "end" },
    ],
    ctx,
  )
  assert.deepEqual(outcome, { stopReason: "end_turn", usage: acpUsage([{ usage }]) })
  const set = await runSteps(
    [
      {
        do: "model",
        calls: 1,
        retries: 0,
        tools: [],
        parallel: false,
        stream: false,
        say: false,
        keepErrors: false,
        text: "x",
      },
      {
        do: "end",
        usage: { inputTokens: 1, outputTokens: 1, thoughtTokens: 0, cachedReadTokens: 0 },
      },
    ],
    { ...ctx, modelResults: undefined, saved: new Map([["prompt", { text: "x" }]]) },
  )
  assert.deepEqual(set.usage, {
    inputTokens: 1,
    outputTokens: 1,
    thoughtTokens: 0,
    cachedReadTokens: 0,
  })
})

test("a stream framed with CRLF or CR, with multi-line data and comments, is read whole", async (t) => {
  const frames = [
    'event: message_start\r\ndata: {"type":"message_start","message":{"id":"m1","usage":{"input_tokens":3}}}\r\n\r\n',
    ": keep-alive\r\r",
    'data: {"type":"content_block_delta",\ndata: "delta":{"type":"text_delta","text":"hi"}}\n\n',
    'data: {"type":"message_stop"}\r\n\r\n',
  ]
  const server = createServer((req, res) => {
    req.resume()
    req.on("end", () => {
      res.writeHead(200, { "content-type": "text/event-stream", "request-id": "r1" })
      res.end(frames.join(""))
    })
  })
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
  t.after(() => server.close())
  const helper = helperScript(t, "k")
  const endpoint = modelEndpoint(
    "claude",
    { ANTHROPIC_BASE_URL: `http://127.0.0.1:${server.address().port}` },
    { settings: { apiKeyHelper: helper.script } },
  )
  const result = await callModel(endpoint, { model: "m", text: "x", stream: true })
  assert.equal(result.cut, false)
  assert.equal(result.complete, true)
  assert.equal(result.text, "hi")
  assert.equal(result.responseId, "m1")
})
