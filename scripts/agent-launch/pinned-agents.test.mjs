import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { after, test } from "node:test"
import { fileURLToPath } from "node:url"
import {
  FAKE_MODELS,
  startFakeModelProvider,
} from "../../verification/desktop/scripts/lib/fake-model-provider.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "../..")
const harnesses = join(root, "crates/nessa-sdk/harnesses")
const DEAD_PROXY = "http://127.0.0.1:9"
const TURN_MS = 120_000
const LEAKED = {
  ANTHROPIC_API_KEY: "leaked-anthropic",
  CLAUDE_CODE_OAUTH_TOKEN: "leaked-oauth",
  ANTHROPIC_AUTH_TOKEN: "leaked-auth",
  OPENAI_API_KEY: "leaked-openai",
  CODEX_API_KEY: "leaked-codex",
}
const AGENTS = {
  claude: {
    bin: "claude-acp/node_modules/.bin/claude-agent-acp",
    model: FAKE_MODELS.anthropic,
  },
  codex: { bin: "codex-acp/node_modules/.bin/codex-acp", model: FAKE_MODELS.responses },
}

const scratch = mkdtempSync(join(tmpdir(), "pinned-agents-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

function launcher() {
  if (process.env.NESSA_AGENT_LAUNCH_EXAMPLE)
    return process.env.NESSA_AGENT_LAUNCH_EXAMPLE
  execFileSync(
    "cargo",
    ["build", "-q", "-p", "nessa-agent-launch", "--example", "launch"],
    {
      cwd: root,
      stdio: "inherit",
    },
  )
  return join(
    process.env.CARGO_TARGET_DIR ?? join(root, "target"),
    "debug/examples/launch",
  )
}

const LAUNCHER = launcher()

function launch(agent, placeholders, nativeHome, inherited) {
  const text = execFileSync(LAUNCHER, [agent, JSON.stringify(placeholders), nativeHome], {
    cwd: root,
    encoding: "utf8",
    env: inherited,
  })
  return JSON.parse(text)
}

function helperScript(dir) {
  const path = join(dir, "token-helper.mjs")
  writeFileSync(
    path,
    [
      `#!${process.execPath}`,
      `import { appendFileSync, readFileSync } from "node:fs"`,
      `const leaked = ${JSON.stringify(Object.keys(LEAKED))}.filter((name) => name in process.env)`,
      `appendFileSync(${JSON.stringify(join(dir, "helper.jsonl"))}, JSON.stringify({ argv: process.argv.slice(2), leaked }) + "\\n")`,
      `process.stdout.write(readFileSync(${JSON.stringify(join(dir, "key.txt"))}, "utf8"))`,
    ].join("\n"),
  )
  chmodSync(path, 0o755)
  return path
}

function helperRuns(dir) {
  const path = join(dir, "helper.jsonl")
  if (!existsSync(path)) return []
  return readFileSync(path, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

function acp(child) {
  let buffer = ""
  let next = 0
  const pending = new Map()
  child.stdout.on("data", (chunk) => {
    buffer += chunk
    for (let at = buffer.indexOf("\n"); at >= 0; at = buffer.indexOf("\n")) {
      const line = buffer.slice(0, at)
      buffer = buffer.slice(at + 1)
      if (!line.trim()) continue
      const message = JSON.parse(line)
      if (
        message.id !== undefined &&
        message.method === undefined &&
        pending.has(message.id)
      ) {
        pending.get(message.id)(message)
        pending.delete(message.id)
      } else if (message.id !== undefined && message.method !== undefined) {
        child.stdin.write(
          JSON.stringify({
            jsonrpc: "2.0",
            id: message.id,
            error: { code: -32601, message: "not offered" },
          }) + "\n",
        )
      }
    }
  })
  return (method, params) =>
    new Promise((resolve, reject) => {
      const id = ++next
      const timer = setTimeout(
        () => reject(new Error(`${method} took over ${TURN_MS} ms`)),
        TURN_MS,
      )
      pending.set(id, (message) => {
        clearTimeout(timer)
        resolve(message)
      })
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n")
    })
}

async function turn(agent, { failWith, configFile = true } = {}) {
  const provider = await startFakeModelProvider({ seed: 7 })
  const dir = mkdtempSync(join(scratch, `${agent}-`))
  const home = join(dir, "native")
  mkdirSync(home)
  const helper = helperScript(dir)
  writeFileSync(join(dir, "key.txt"), provider.key("red"))
  const baseUrl = provider.url
  const launched = launch(
    agent,
    {
      ModelBaseUrl: baseUrl,
      TokenHelper: helper,
      Workspace: dir,
      TurnHome: dir,
      EgressProxy: DEAD_PROXY,
    },
    home,
    { PATH: process.env.PATH, HOME: dir, ...LEAKED },
  )
  const env = { ...launched.environment }
  if (agent === "codex") {
    if (configFile)
      writeFileSync(join(home, launched.configFile.name), launched.configFile.text)
    env.CODEX_CONFIG = JSON.stringify({ model: AGENTS.codex.model })
  }
  if (failWith) provider.fail("", { status: failWith, times: 1 })
  const child = spawn(join(harnesses, AGENTS[agent].bin), launched.arguments, {
    cwd: dir,
    env,
    stdio: ["pipe", "pipe", "pipe"],
  })
  child.stderr.resume()
  const call = acp(child)
  try {
    await call("initialize", { protocolVersion: 1, clientCapabilities: {} })
    const meta =
      agent === "claude"
        ? {
            claudeCode: {
              options: {
                model: AGENTS.claude.model,
                settingSources: [],
                settings: { apiKeyHelper: launched.apiKeyHelper },
              },
            },
          }
        : {}
    const opened = await call("session/new", { cwd: dir, mcpServers: [], _meta: meta })
    if (opened.error)
      return { opened, launched, seen: provider.seen(), helper: helperRuns(dir) }
    const prompted = await call("session/prompt", {
      sessionId: opened.result.sessionId,
      prompt: [{ type: "text", text: "say hi" }],
    })
    return {
      opened,
      prompted,
      launched,
      seen: provider
        .seen()
        .filter((request) => /\/(messages|responses)$/.test(request.path)),
      helper: helperRuns(dir),
    }
  } finally {
    child.kill()
    await provider.close()
  }
}

function assertNoLeak(result) {
  const removed = new Set(result.launched.spec.removedCredentials)
  assert.ok(removed.size > 0)
  for (const name of removed)
    assert.equal(result.launched.environment[name], undefined, name)
  for (const run of result.helper) {
    assert.deepEqual(
      run.leaked.filter((name) => removed.has(name)),
      [],
      "a removed credential reached the helper",
    )
  }
}

for (const agent of Object.keys(AGENTS)) {
  test(`${agent}: the helper's token reaches the model past a dead proxy`, async () => {
    const result = await turn(agent)
    assert.equal(
      result.prompted.result?.stopReason,
      "end_turn",
      JSON.stringify(result.prompted),
    )
    assert.equal(result.seen.length, 1)
    assert.equal(result.seen[0].status, 200)
    assert.equal(result.seen[0].account, "red")
    assert.equal(result.seen[0].model, AGENTS[agent].model)
    assert.ok(result.helper.length >= 1)
    assert.deepEqual(result.helper[0].argv, [agent === "claude" ? "anthropic" : "openai"])
    assert.equal(result.launched.environment.HTTPS_PROXY, DEAD_PROXY)
    assert.equal(result.launched.environment.NO_PROXY, "127.0.0.1,localhost")
    assert.equal(result.launched.environment.GIT_CONFIG_VALUE_0, DEAD_PROXY)
    assertNoLeak(result)
  })

  test(`${agent}: a 401 runs the helper again and retries once`, async () => {
    const result = await turn(agent, { failWith: 401 })
    assert.equal(
      result.prompted.result?.stopReason,
      "end_turn",
      JSON.stringify(result.prompted),
    )
    assert.deepEqual(
      result.seen.map((request) => request.status),
      [401, 200],
    )
    const before = (await turn(agent)).helper.length
    assert.equal(
      result.helper.length,
      before + 1,
      "one more helper run than a clean turn",
    )
    assertNoLeak(result)
  })

  test(`${agent}: a 403 is retried, ${agent === "claude" ? "with" : "without"} a new helper run`, async () => {
    const result = await turn(agent, { failWith: 403 })
    assert.equal(
      result.prompted.result?.stopReason,
      "end_turn",
      JSON.stringify(result.prompted),
    )
    assert.deepEqual(
      result.seen.map((request) => request.status),
      [403, 200],
    )
    const before = (await turn(agent)).helper.length
    assert.equal(result.helper.length, before + (agent === "claude" ? 1 : 0))
  })
}

test("codex: the provider entry has to be in its config file, not only in CODEX_CONFIG", async () => {
  const result = await turn("codex", { configFile: false })
  assert.equal(result.opened.error?.message, "Authentication required")
  assert.equal(result.seen.length, 0)
  assert.equal(result.launched.spec.session.codexDelivery, "configFile")
})
