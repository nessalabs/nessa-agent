/**
 * A scenario turn, one test per row of the state table in
 * `scripted-scenario.mjs`, and the process that runs one: the gateway's
 * replies are written to the agent's stdin, as a gateway would.
 */
import { strict as assert } from "node:assert"
import { spawn } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { createInterface } from "node:readline"
import { after, test } from "node:test"
import { fileURLToPath, pathToFileURL } from "node:url"

import { exited } from "./local-gateway.mjs"
import { CLAUDE_CALL_ID } from "./scripted-frames.mjs"
import {
  ALLOW_ONCE,
  DENY_ONCE,
  branchFor,
  filled,
  parseScenario,
  permissionCall,
  promptFiles,
  promptImages,
  promptArguments,
  promptText,
  runSteps,
  scenarioScript,
  turnFor,
} from "./scripted-scenario.mjs"
import {
  TEXT_REPLY_APP_PROMPT,
  TEXT_REPLY_SCENARIO,
  WINDOW_SCENARIO,
} from "./scenarios.mjs"

const here = dirname(fileURLToPath(import.meta.url))
const mcptest = {
  name: "mcptest",
  command: process.execPath,
  args: [join(here, "server.mjs")],
  env: [],
}

const started = []
after(() => {
  for (const child of started) if (child.exitCode === null) child.kill("SIGKILL")
})

const windowScenario = () =>
  parseScenario(JSON.parse(readFileSync(WINDOW_SCENARIO, "utf8")))

/** The agent as `agent` running `scenario` (a file path or an object written to a temp file). */
function start(agent, scenario, env = {}) {
  const file =
    typeof scenario === "string"
      ? scenario
      : join(mkdtempSync(join(tmpdir(), "scripted-scenario-")), "scenario.json")
  if (typeof scenario !== "string") writeFileSync(file, JSON.stringify(scenario))
  const child = spawn(
    process.execPath,
    [join(here, "scripted-agent.mjs"), agent, "--scenario", file],
    { env: { ...process.env, ...env }, stdio: ["pipe", "pipe", "pipe"] },
  )
  started.push(child)
  const notes = []
  const incoming = []
  const waiting = []
  const requests = []
  const requestWaiters = []
  createInterface({ input: child.stdout }).on("line", (line) => {
    const message = JSON.parse(line)
    if (message.method && message.id !== undefined) {
      requests.push(message)
      requestWaiters.shift()?.(message)
      return
    }
    if (message.id === undefined) return notes.push(message)
    const wait = waiting.find((each) => each.id === message.id)
    if (!wait) return
    waiting.splice(waiting.indexOf(wait), 1)
    wait.done({ ...message, notes: notes.splice(0) })
  })
  let next = 1
  return {
    child,
    stderr: "",
    request: (method, params) =>
      new Promise((done, fail) => {
        const id = next++
        const timer = setTimeout(() => fail(new Error(`no answer to ${method}`)), 20_000)
        waiting.push({
          id,
          done: (answer) => {
            clearTimeout(timer)
            done(answer)
          },
        })
        child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`)
      }),
    notify: (method, params) =>
      child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", method, params })}\n`),
    respond: (id, result) =>
      child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id, result })}\n`),
    /** The next request the agent sends, or one already queued. */
    nextRequest: () =>
      new Promise((done, fail) => {
        const queued = requests.shift()
        if (queued) return done(queued)
        const timer = setTimeout(
          () => fail(new Error("the agent sent no request")),
          20_000,
        )
        requestWaiters.push((message) => {
          clearTimeout(timer)
          done(message)
        })
      }),
  }
}

const claudeOpen = {
  cwd: here,
  mcpServers: [mcptest],
  _meta: { claudeCode: { options: { model: "claude-test" } } },
}

test("usage-limit sends the selected harness's exact failure frame", async () => {
  for (const provider of ["claude", "codex"]) {
    const agent = start(
      provider,
      { turns: [{ steps: [{ do: "usage-limit" }] }] },
      provider === "codex" ? { CODEX_CONFIG: JSON.stringify({ model: "gpt-test" }) } : {},
    )
    await agent.request("initialize", {})
    const opened = await agent.request("session/new", claudeOpen)
    assert.equal(opened.error, undefined)
    const result = await agent.request("session/prompt", {
      sessionId: opened.result.sessionId,
      prompt: [],
    })
    assert.deepEqual(
      result.error,
      provider === "codex"
        ? {
            code: -32603,
            message: "Usage limit exceeded",
            data: { codexErrorInfo: "usageLimitExceeded" },
          }
        : { code: -32603, message: "You've hit your weekly limit" },
    )
    assert.equal(result.result, undefined)
    agent.child.stdin.end()
    await exited(agent.child)
  }
})

test("auth-required refuses the prompt with ACP's Authentication required", async () => {
  const agent = start("claude", { turns: [{ steps: [{ do: "auth-required" }] }] })
  await agent.request("initialize", {})
  const opened = await agent.request("session/new", claudeOpen)
  assert.equal(opened.error, undefined)
  const result = await agent.request("session/prompt", {
    sessionId: opened.result.sessionId,
    prompt: [],
  })
  assert.deepEqual(result.error, { code: -32000, message: "Authentication required" })
  assert.equal(result.result, undefined)
  agent.child.stdin.end()
  await exited(agent.child)
})

test("sign-in-expired sends the selected harness's own expired-login frame", async () => {
  const expected = {
    claude: {
      code: -32603,
      message: "Failed to authenticate: OAuth session expired and could not be refreshed",
      data: { errorKind: "authentication_failed" },
    },
    codex: {
      code: -32603,
      message: "unauthorized",
      data: { message: "unauthorized", codexErrorInfo: "unauthorized" },
    },
  }
  for (const [name, error] of Object.entries(expected)) {
    const agent = start(
      name,
      { turns: [{ steps: [{ do: "sign-in-expired" }] }] },
      name === "codex" ? { CODEX_CONFIG: JSON.stringify({ model: "gpt-test" }) } : {},
    )
    await agent.request("initialize", {})
    const opened = await agent.request(
      "session/new",
      name === "claude" ? claudeOpen : { cwd: here, mcpServers: [mcptest] },
    )
    assert.equal(opened.error, undefined)
    const result = await agent.request("session/prompt", {
      sessionId: opened.result.sessionId,
      prompt: [],
    })
    assert.deepEqual(result.error, error)
    agent.child.stdin.end()
    await exited(agent.child)
  }
})

test("auth-required is terminal and takes no fields", () => {
  for (const steps of [
    [{ do: "auth-required" }, { do: "end" }],
    [{ do: "auth-required", code: 1 }],
    [{ do: "sign-in-expired" }, { do: "end" }],
    [{ do: "sign-in-expired", code: 1 }],
  ])
    assert.throws(() => parseScenario({ turns: [{ steps }] }))
})

test("a generic Claude-looking failure on Codex remains unclassified wire data", async () => {
  const agent = start(
    "codex",
    {
      turns: [{ steps: [{ do: "fail", message: "You've hit your weekly limit" }] }],
    },
    { CODEX_CONFIG: JSON.stringify({ model: "gpt-test" }) },
  )
  await agent.request("initialize", {})
  const opened = await agent.request("session/new", { cwd: here, mcpServers: [mcptest] })
  assert.equal(opened.error, undefined)
  const result = await agent.request("session/prompt", {
    sessionId: opened.result.sessionId,
    prompt: [],
  })
  assert.deepEqual(result.error, {
    code: -32603,
    message: "You've hit your weekly limit",
  })
  agent.child.stdin.end()
  await exited(agent.child)
})

test("usage-limit is terminal and accepts no invented provider fields", () => {
  for (const steps of [
    [{ do: "usage-limit" }, { do: "end" }],
    [{ do: "usage-limit", provider: "claude" }],
  ])
    assert.throws(() => parseScenario({ turns: [{ steps }] }))
})

test("an end may carry the prompt result's token counts, and only whole ones", async () => {
  const usage = { inputTokens: 120, outputTokens: 30, cachedReadTokens: 64 }
  const { turns } = parseScenario({ turns: [{ steps: [{ do: "end", usage }] }] })
  assert.deepEqual(turns[0].steps, [{ do: "end", usage }])
  assert.deepEqual(await runSteps(turns[0].steps, { cancelled: () => false }), {
    stopReason: "end_turn",
    usage,
  })
  for (const bad of [{}, { inputTokens: -1 }, { inputTokens: 1.5 }, { used: 4 }, "120"])
    assert.throws(() =>
      parseScenario({ turns: [{ steps: [{ do: "end", usage: bad }] }] }),
    )
})

test("parse rejects a scenario that is not a non-empty turn list", () => {
  for (const value of [
    {},
    { turns: [] },
    { turns: [{ steps: [] }] },
    { extra: true, turns: [{ steps: [{ do: "end" }] }] },
  ])
    assert.throws(() => parseScenario(value))
})

test("parse rejects a step the table does not have, and a branch that waits again", () => {
  assert.throws(() => parseScenario({ turns: [{ steps: [{ do: "sing" }] }] }))
  assert.throws(() =>
    parseScenario({
      turns: [
        {
          steps: [
            {
              do: "permission",
              tool: "report_rows",
              arguments: {},
              title: "Report",
              on: {
                "allow-once": [
                  {
                    do: "permission",
                    tool: "report_rows",
                    arguments: {},
                    title: "Again",
                    on: {},
                  },
                ],
              },
            },
          ],
        },
      ],
    }),
  )
  assert.throws(() =>
    parseScenario({
      turns: [
        {
          steps: [
            { do: "fail", message: "first" },
            { do: "text", chunks: ["after"] },
          ],
        },
      ],
    }),
  )
})

test("parse rejects a second turn with no when, which turnFor would never reach", () => {
  assert.throws(
    () =>
      parseScenario({
        turns: [
          { steps: [{ do: "end" }] },
          { steps: [{ do: "text", chunks: ["later"] }] },
        ],
      }),
    /two turns match any prompt/,
  )
})

test("parse rejects a later when that contains an earlier one", () => {
  assert.throws(
    () =>
      parseScenario({
        turns: [
          { when: "turn", steps: [{ do: "end" }] },
          { when: "fail the turn", steps: [{ do: "end" }] },
        ],
      }),
    /a turn matching fail the turn already matches turn/,
  )
  const specificFirst = parseScenario({
    turns: [
      { when: "fail the turn", steps: [{ do: "end" }] },
      { when: "turn", steps: [{ do: "text", chunks: ["General."] }] },
    ],
  })
  assert.equal(turnFor(specificFirst, "fail the turn").when, "fail the turn")
  assert.equal(turnFor(specificFirst, "the turn").when, "turn")
})

test("parse rejects two turns that match the same prompt, and an unknown answer", () => {
  assert.throws(() =>
    parseScenario({
      turns: [
        { when: "same", steps: [{ do: "end" }] },
        { when: "same", steps: [{ do: "end" }] },
      ],
    }),
  )
  assert.throws(() =>
    parseScenario({
      turns: [
        {
          steps: [
            {
              do: "permission",
              tool: "report_rows",
              arguments: {},
              title: "Report",
              on: { always: [{ do: "end" }] },
            },
          ],
        },
      ],
    }),
  )
})

test("the window scenario parses, and the first named turn wins over the fallback", () => {
  const scenario = windowScenario()
  assert.equal(turnFor(scenario, "please permission now").when, "permission")
  assert.equal(turnFor(scenario, "fail the turn now").when, "fail the turn")
  assert.equal(turnFor(scenario, "nothing"), null)
  const withFallback = parseScenario({
    turns: [
      { when: "named", steps: [{ do: "end" }] },
      { steps: [{ do: "text", chunks: ["fallback"] }] },
    ],
  })
  assert.equal(turnFor(withFallback, "a named prompt").when, "named")
  assert.equal(turnFor(withFallback, "other").when, undefined)
  assert.equal(
    promptText([
      { type: "text", text: "A" },
      { type: "image" },
      { type: "text", text: "B" },
    ]),
    "AB",
  )
  assert.deepEqual(
    promptArguments('stress open r3 args:{"threadId":"t","where":"right"} :args s1'),
    { threadId: "t", where: "right" },
  )
  assert.deepEqual(promptArguments("stress open r3 s1"), {})
  assert.throws(() => promptArguments("x args:[1] :args"))
  assert.equal(promptImages([{ type: "text", text: "A" }]), "none")
  assert.equal(
    promptImages([
      {
        type: "image",
        mimeType: "image/png",
        data: Buffer.from("four").toString("base64"),
      },
      { type: "text", text: "B" },
      { type: "image", mimeType: "image/jpeg", data: "" },
    ]),
    "image/png 4 bytes, image/jpeg 0 bytes",
  )
})

test("file selectors are exclusive and match resource links before the fallback", () => {
  const end = [{ do: "end" }]
  assert.throws(
    () => parseScenario({ turns: [{ when: "text", whenFile: "file", steps: end }] }),
    /has both when and whenFile/,
  )
  assert.throws(
    () =>
      parseScenario({
        turns: [
          { whenFile: "file", steps: end },
          { whenFile: "file.txt", steps: end },
        ],
      }),
    /already matches file/,
  )
  const parsed = parseScenario({
    turns: [
      { steps: end },
      { when: "file", steps: end },
      { whenFile: "file", steps: end },
    ],
  })
  assert.equal(
    turnFor(parsed, "", [{ type: "resource_link", name: "file.txt" }]).whenFile,
    "file",
  )
  assert.equal(turnFor(parsed, "file").when, "file")
  assert.equal(turnFor(parsed, "", [{ type: "text", name: "file" }]).whenFile, undefined)
})

test("promptFiles says each linked file by name and what the agent finds at its link", () => {
  const dir = mkdtempSync(join(tmpdir(), "prompt-files-"))
  try {
    const placed = join(dir, "notes.txt")
    writeFileSync(placed, "the placed bytes")
    assert.equal(promptFiles([{ type: "text", text: "A" }]), "none")
    assert.equal(
      promptFiles([
        { type: "resource_link", name: "notes.txt", uri: pathToFileURL(placed).href },
        {
          type: "resource_link",
          name: "gone.pdf",
          uri: pathToFileURL(join(dir, "gone.pdf")).href,
        },
      ]),
      'notes.txt = "the placed bytes", gone.pdf = "missing"',
    )
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test("scenarioScript reads the window file's steps, which are the check's expected strings", () => {
  const scenario = windowScenario()
  const script = scenarioScript(scenario)
  const permission = scenario.turns.find((turn) =>
    turn.steps.some((step) => step.do === "permission"),
  )
  const ask = permission.steps.find((step) => step.do === "permission")
  assert.equal(
    script.asking,
    permission.steps.find((step) => step.do === "text").chunks.join(""),
  )
  assert.equal(script.title, ask.title)
  assert.equal(
    script.allowed,
    ask.on[ALLOW_ONCE].find((step) => step.do === "text").chunks.join(""),
  )
  assert.equal(script.permission, permission.when)
  assert.deepEqual(
    scenario.turns.map((turn) => turn.when),
    ["permission", "fail the turn", "cancel the turn"],
  )
  assert.equal(script.beforeFailure, "Before the failure.")
  assert.equal(script.beforeCancel, "Before cancel.")
})

test("branchFor follows the table: selection, a later cancel, and a withdrawn review", () => {
  const on = { [ALLOW_ONCE]: [{ do: "end" }], [DENY_ONCE]: [{ do: "end" }] }
  assert.equal(
    branchFor({ outcome: { outcome: "selected", optionId: ALLOW_ONCE } }, false, on).kind,
    "branch",
  )
  assert.deepEqual(
    branchFor({ outcome: { outcome: "selected", optionId: ALLOW_ONCE } }, true, on),
    { kind: "stop", stopReason: "cancelled" },
  )
  assert.deepEqual(branchFor({ outcome: { outcome: "cancelled" } }, false, on), {
    kind: "stop",
    stopReason: "cancelled",
  })
  const withdrawn = branchFor({ outcome: { outcome: "cancelled" } }, false, {
    ...on,
    cancelled: [{ do: "text", chunks: ["Withdrawn."] }],
  })
  assert.equal(withdrawn.kind, "branch")
  assert.equal(
    branchFor({ outcome: { outcome: "selected", optionId: "other" } }, false, on).kind,
    "fail",
  )
  assert.equal(branchFor({}, false, on).kind, "fail")
})

test("permission frames name the tool the way each harness does", () => {
  const claude = permissionCall("claude", {
    id: "toolu_1",
    tool: "report_rows",
    title: "Report the rows",
    arguments: {},
  })
  assert.equal(claude.update._meta.claudeCode.toolName, "mcp__mcptest__report_rows")
  assert.deepEqual(claude.update.rawInput, {})
  const codex = permissionCall("codex", {
    id: "exec-1",
    tool: "report_rows",
    title: "Report the rows",
    arguments: { id: 1 },
  })
  assert.equal(codex.update._meta.is_mcp_tool_call, true)
  assert.deepEqual(codex.update.rawInput, {
    server: "mcptest",
    tool: "report_rows",
    arguments: { id: 1 },
  })
  assert.deepEqual(
    codex.request("session").options.map((option) => option.optionId),
    [ALLOW_ONCE, DENY_ONCE],
  )
})

test("text chunks share one message id, and a prompt the scenario does not answer fails", async () => {
  const agent = start("claude", {
    turns: [
      { when: "hello", steps: [{ do: "text", chunks: ["Hel", "lo"] }, { do: "end" }] },
    ],
  })
  await agent.request("initialize", {})
  const opened = await agent.request("session/new", claudeOpen)
  const sessionId = opened.result.sessionId
  const turn = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "say hello" }],
  })
  assert.equal(turn.result.stopReason, "end_turn")
  const chunks = turn.notes.map((note) => note.params.update)
  assert.deepEqual(
    chunks.map((update) => update.content.text),
    ["Hel", "lo"],
  )
  assert.equal(chunks[0].messageId, chunks[1].messageId)
  const missed = await agent.request("session/prompt", {
    sessionId,
    prompt: [{ type: "text", text: "something else" }],
  })
  assert.match(missed.error.message, /does not answer/)
  agent.child.stdin.end()
  assert.equal(await exited(agent.child, 5000), true)
})

test("allow runs the branch's tool call; deny does not; a cancel beats a later allow", async () => {
  const scenario = {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report the rows",
            on: {
              "allow-once": [
                { do: "tool", tool: "report_rows", arguments: {} },
                { do: "text", chunks: ["Allowed."] },
              ],
              "deny-once": [{ do: "text", chunks: ["Denied."] }],
            },
          },
          { do: "end" },
        ],
      },
    ],
  }
  const allow = start("claude", scenario)
  await allow.request("initialize", {})
  const allowSession = (await allow.request("session/new", claudeOpen)).result.sessionId
  const allowing = allow.request("session/prompt", {
    sessionId: allowSession,
    prompt: [],
  })
  const asked = await allow.nextRequest()
  assert.equal(asked.method, "session/request_permission")
  assert.equal(
    asked.params.toolCall._meta.claudeCode.toolName,
    "mcp__mcptest__report_rows",
  )
  allow.respond(asked.id, { outcome: { outcome: "selected", optionId: ALLOW_ONCE } })
  const allowed = await allowing
  assert.equal(allowed.result.stopReason, "end_turn")
  const updates = allowed.notes.map((note) => note.params.update)
  assert.equal(updates.at(-1).content.text, "Allowed.")
  const completion = updates.find((update) => update.status === "completed")
  assert.equal(completion.toolCallId, asked.params.toolCall.toolCallId)
  assert.equal(
    completion.content[0].content.text.includes("rows") ||
      completion.content[0].content.text.length > 0,
    true,
  )

  const deny = start("claude", scenario)
  await deny.request("initialize", {})
  const denySession = (await deny.request("session/new", claudeOpen)).result.sessionId
  const denying = deny.request("session/prompt", { sessionId: denySession, prompt: [] })
  const denial = await deny.nextRequest()
  deny.respond(denial.id, { outcome: { outcome: "selected", optionId: DENY_ONCE } })
  const denied = await denying
  assert.equal(denied.result.stopReason, "end_turn")
  assert.equal(
    denied.notes.some((note) => note.params.update.content?.text === "Denied."),
    true,
  )
  assert.equal(
    denied.notes.some(
      (note) =>
        note.params.update.toolCallId === denial.params.toolCall.toolCallId &&
        note.params.update.status === "failed",
    ),
    true,
  )

  const race = start("claude", scenario)
  await race.request("initialize", {})
  const raceSession = (await race.request("session/new", claudeOpen)).result.sessionId
  const racing = race.request("session/prompt", { sessionId: raceSession, prompt: [] })
  const pending = await race.nextRequest()
  race.notify("session/cancel", { sessionId: raceSession })
  race.respond(pending.id, { outcome: { outcome: "selected", optionId: ALLOW_ONCE } })
  const cancelled = await racing
  assert.equal(cancelled.result.stopReason, "cancelled")
  assert.equal(
    cancelled.notes.some((note) => note.params.update.content?.text === "Allowed."),
    false,
  )
})

test("end inside a branch ends the turn, and a branch that finishes runs the next step", async () => {
  const permission = (branch) => ({
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: { "allow-once": branch },
          },
          { do: "text", chunks: ["After."] },
        ],
      },
    ],
  })
  const ended = start("claude", permission([{ do: "end" }]))
  await ended.request("initialize", {})
  const endedId = (await ended.request("session/new", claudeOpen)).result.sessionId
  const ending = ended.request("session/prompt", { sessionId: endedId, prompt: [] })
  const endedAsk = await ended.nextRequest()
  ended.respond(endedAsk.id, { outcome: { outcome: "selected", optionId: ALLOW_ONCE } })
  const stopped = await ending
  assert.equal(stopped.result.stopReason, "end_turn")
  assert.equal(
    stopped.notes.some((note) => note.params.update.content?.text === "After."),
    false,
  )

  const continued = start("claude", permission([{ do: "text", chunks: ["Branch."] }]))
  await continued.request("initialize", {})
  const continuedId = (await continued.request("session/new", claudeOpen)).result
    .sessionId
  const continuing = continued.request("session/prompt", {
    sessionId: continuedId,
    prompt: [],
  })
  const continuedAsk = await continued.nextRequest()
  continued.respond(continuedAsk.id, {
    outcome: { outcome: "selected", optionId: ALLOW_ONCE },
  })
  const finished = await continuing
  assert.equal(finished.result.stopReason, "end_turn")
  const texts = finished.notes.map((note) => note.params.update.content?.text)
  assert.equal(texts.includes("Branch."), true)
  assert.equal(texts.includes("After."), true)
})

test("an unusable permission answer fails the announced call", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: { "allow-once": [{ do: "end" }] },
          },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const turn = agent.request("session/prompt", { sessionId, prompt: [] })
  const asked = await agent.nextRequest()
  agent.respond(asked.id, { outcome: { outcome: "nope" } })
  const done = await turn
  assert.match(done.error.message, /not a selection or a cancellation/)
  assert.equal(
    done.notes.some(
      (note) =>
        note.params.update.toolCallId === asked.params.toolCall.toolCallId &&
        note.params.update.status === "failed",
    ),
    true,
  )
})

test("a tool step after a denial is a new call, and the denied call is failed", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: { "deny-once": [{ do: "text", chunks: ["Denied."] }] },
          },
          { do: "tool", tool: "report_rows", arguments: {} },
          { do: "end" },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const turn = agent.request("session/prompt", { sessionId, prompt: [] })
  const asked = await agent.nextRequest()
  agent.respond(asked.id, { outcome: { outcome: "selected", optionId: DENY_ONCE } })
  const done = await turn
  assert.equal(done.result.stopReason, "end_turn")
  const updates = done.notes.map((note) => note.params.update)
  const deniedId = asked.params.toolCall.toolCallId
  assert.equal(
    updates.some(
      (update) => update.toolCallId === deniedId && update.status === "failed",
    ),
    true,
  )
  const completed = updates.find((update) => update.status === "completed")
  assert.notEqual(completed.toolCallId, deniedId)
})

test("a withdrawn review with no branch ends cancelled, and one with a branch runs it", async () => {
  const bare = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: { "allow-once": [{ do: "text", chunks: ["Allowed."] }] },
          },
        ],
      },
    ],
  })
  await bare.request("initialize", {})
  const bareId = (await bare.request("session/new", claudeOpen)).result.sessionId
  const bareTurn = bare.request("session/prompt", { sessionId: bareId, prompt: [] })
  const bareAsk = await bare.nextRequest()
  bare.respond(bareAsk.id, { outcome: { outcome: "cancelled" } })
  assert.equal((await bareTurn).result.stopReason, "cancelled")

  const branched = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: {
              "allow-once": [{ do: "end" }],
              cancelled: [{ do: "text", chunks: ["Withdrawn."] }],
            },
          },
        ],
      },
    ],
  })
  await branched.request("initialize", {})
  const branchedId = (await branched.request("session/new", claudeOpen)).result.sessionId
  const branchedTurn = branched.request("session/prompt", {
    sessionId: branchedId,
    prompt: [],
  })
  const branchedAsk = await branched.nextRequest()
  branched.respond(branchedAsk.id, { outcome: { outcome: "cancelled" } })
  const withdrawn = await branchedTurn
  assert.equal(withdrawn.result.stopReason, "end_turn")
  assert.equal(
    withdrawn.notes.some((note) => note.params.update.content?.text === "Withdrawn."),
    true,
  )
  assert.equal(
    withdrawn.notes.some(
      (note) =>
        note.params.update.toolCallId === branchedAsk.params.toolCall.toolCallId &&
        note.params.update.status === "failed",
    ),
    true,
  )
})

test("a failure after text fails the turn and keeps the text; wait-cancel ends cancelled", async () => {
  const failing = start("claude", {
    turns: [
      {
        steps: [
          { do: "text", chunks: ["Before the failure."] },
          { do: "fail", message: "the scenario stopped the turn" },
        ],
      },
    ],
  })
  await failing.request("initialize", {})
  const failId = (await failing.request("session/new", claudeOpen)).result.sessionId
  const failed = await failing.request("session/prompt", {
    sessionId: failId,
    prompt: [],
  })
  assert.match(failed.error.message, /the scenario stopped the turn/)
  assert.equal(failed.notes.at(-1).params.update.content.text, "Before the failure.")

  const waiting = start("claude", {
    turns: [
      { steps: [{ do: "text", chunks: ["Before cancel."] }, { do: "wait-cancel" }] },
    ],
  })
  await waiting.request("initialize", {})
  const waitId = (await waiting.request("session/new", claudeOpen)).result.sessionId
  const pending = waiting.request("session/prompt", { sessionId: waitId, prompt: [] })
  await new Promise((resolve) => setTimeout(resolve, 50))
  waiting.notify("session/cancel", { sessionId: waitId })
  const cancelled = await pending
  assert.equal(cancelled.result.stopReason, "cancelled")
  assert.equal(cancelled.notes.at(-1).params.update.content.text, "Before cancel.")
})

test("a second prompt while one is waiting is refused, and the first still answers", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: { "allow-once": [{ do: "text", chunks: ["Allowed."] }] },
          },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const first = agent.request("session/prompt", { sessionId, prompt: [] })
  const asked = await agent.nextRequest()
  const second = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.match(second.error.message, /already in a prompt/)
  agent.respond(asked.id, { outcome: { outcome: "selected", optionId: ALLOW_ONCE } })
  const answered = await first
  assert.equal(answered.result.stopReason, "end_turn")
  assert.equal(
    answered.notes.some((note) => note.params.update.content?.text === "Allowed."),
    true,
  )
  assert.equal(
    answered.notes.some(
      (note) =>
        note.params.update.toolCallId === asked.params.toolCall.toolCallId &&
        note.params.update.status === "failed",
    ),
    true,
  )
  agent.child.stdin.end()
  assert.equal(await exited(agent.child, 5000), true)
})

test("codex allow carries no claude call id on the MCP call", async () => {
  const agent = start(
    "codex",
    {
      turns: [
        {
          steps: [
            {
              do: "permission",
              tool: "report_rows",
              arguments: {},
              title: "Report the rows",
              on: {
                "allow-once": [{ do: "tool", tool: "report_rows", arguments: {} }],
              },
            },
          ],
        },
      ],
    },
    { CODEX_CONFIG: JSON.stringify({ model: "gpt-test" }) },
  )
  await agent.request("initialize", {})
  const sessionId = (
    await agent.request("session/new", { cwd: here, mcpServers: [mcptest] })
  ).result.sessionId
  const pending = agent.request("session/prompt", { sessionId, prompt: [] })
  const asked = await agent.nextRequest()
  assert.equal(asked.params.toolCall._meta.is_mcp_tool_call, true)
  assert.equal(asked.params.toolCall._meta[CLAUDE_CALL_ID], undefined)
  agent.respond(asked.id, { outcome: { outcome: "selected", optionId: ALLOW_ONCE } })
  const turn = await pending
  assert.equal(turn.result.stopReason, "end_turn")
  assert.equal(
    turn.notes.some(
      (note) => note.params.update.toolCallId === asked.params.toolCall.toolCallId,
    ),
    true,
  )
})

test("text-reply answers any prompt with Ready, and show the server's app calls review_rows", () => {
  const scenario = parseScenario(JSON.parse(readFileSync(TEXT_REPLY_SCENARIO, "utf8")))
  const plain = turnFor(scenario, "Wabc: reply with exactly that word")
  assert.equal(plain?.when, undefined)
  assert.equal(plain?.steps[0].chunks.join(""), "Ready.")
  const app = turnFor(scenario, TEXT_REPLY_APP_PROMPT)
  assert.equal(app?.when, TEXT_REPLY_APP_PROMPT)
  assert.deepEqual(app?.steps[0], { do: "tool", tool: "review_rows", arguments: {} })
  const marked = turnFor(scenario, `A123: ${TEXT_REPLY_APP_PROMPT}`)
  assert.equal(marked, app)
})

test("a session in full access asks nothing: the permission runs its allow-once branch", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          {
            do: "permission",
            tool: "report_rows",
            arguments: {},
            title: "Report",
            on: {
              "allow-once": [{ do: "text", chunks: ["Allowed."] }],
              "deny-once": [{ do: "text", chunks: ["Denied."] }],
            },
          },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const set = await agent.request("session/set_config_option", {
    sessionId,
    configId: "mode",
    value: "bypassPermissions",
  })
  assert.equal(
    set.result.configOptions.find((option) => option.id === "mode").currentValue,
    "bypassPermissions",
  )
  const done = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.equal(done.result.stopReason, "end_turn")
  assert.equal(
    done.notes.some((note) => note.params.update.content?.text === "Allowed."),
    true,
  )
})

test("a text step that continues adds to the message before it", async () => {
  const notes = []
  let made = 0
  await runSteps(
    [
      { do: "text", chunks: ["One."] },
      { do: "pause", ms: 0 },
      { do: "text", continues: true, chunks: ["Two."] },
      { do: "text", chunks: ["Three."] },
    ],
    {
      cancelled: () => false,
      update: (frame) => notes.push(frame.messageId),
      messageId: () => `m${++made}`,
    },
  )
  assert.deepEqual(notes, ["m1", "m1", "m2"])
  assert.throws(
    () =>
      parseScenario({
        turns: [{ steps: [{ do: "text", chunks: ["x"], continues: 1 }] }],
      }),
    /continues/,
  )
})

test("a pause sleeps only after the gateway has queued the update before it", async () => {
  const order = []
  const outcome = await runSteps([{ do: "pause", ms: 400 }], {
    cancelled: () => false,
    accepted: async () => {
      order.push("queued")
    },
    untilCancelledOr: async (ms) => {
      order.push(ms)
    },
  })
  assert.equal(outcome.stopReason, "end_turn")
  assert.deepEqual(order, ["queued", 400])

  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "text", chunks: ["Before."] },
          { do: "pause", ms: 30 },
          { do: "text", chunks: ["After."] },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const pending = agent.request("session/prompt", { sessionId, prompt: [] })
  const accept = await agent.nextRequest()
  assert.equal(accept.method, "session/accept")
  const early = await Promise.race([
    pending.then(() => "done"),
    new Promise((resolve) => setTimeout(() => resolve("waiting"), 80)),
  ])
  assert.equal(early, "waiting")
  agent.respond(accept.id, {})
  const done = await pending
  assert.equal(done.result.stopReason, "end_turn")
  assert.equal(
    done.notes.some((note) => note.params.update.content?.text === "After."),
    true,
  )
})

test("a pause holds the turn, and a cancel during it ends the turn cancelled", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "text", chunks: ["Before."] },
          { do: "pause", ms: 60_000 },
          { do: "text", chunks: ["After."] },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const pending = agent.request("session/prompt", { sessionId, prompt: [] })
  await new Promise((resolve) => setTimeout(resolve, 50))
  agent.notify("session/cancel", { sessionId })
  const cancelled = await pending
  assert.equal(cancelled.result.stopReason, "cancelled")
  assert.equal(
    cancelled.notes.some((note) => note.params.update.content?.text === "After."),
    false,
  )
  assert.throws(
    () => parseScenario({ turns: [{ steps: [{ do: "pause", ms: -1 }] }] }),
    /whole number of ms/,
  )
})

test("a saved result fills later arguments and text, and a tool names its server", async () => {
  const saved = new Map([["thread", { threadId: "t-1", nested: { count: 2 } }]])
  assert.deepEqual(
    filled(
      { threadId: "${thread.threadId}", list: ["${thread.nested.count}"], n: 1 },
      saved,
    ),
    { threadId: "t-1", list: [2], n: 1 },
  )
  assert.equal(filled("made ${thread.threadId}.", saved), "made t-1.")
  assert.equal(filled("${missing.x}", saved), "${missing.x}")
  const parsed = parseScenario({
    turns: [
      {
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "create_thread",
            arguments: {},
            save: "thread",
          },
        ],
      },
    ],
  })
  assert.deepEqual(parsed.turns[0].steps[0], {
    do: "tool",
    tool: "create_thread",
    arguments: {},
    server: "nessa-agents",
    save: "thread",
  })
  assert.throws(
    () =>
      parseScenario({
        turns: [{ steps: [{ do: "tool", tool: "x", arguments: {}, server: "a b" }] }],
      }),
    /a tool name is/,
  )
})

test("a saved call fills the next call's arguments through the real stand-in", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "tool", tool: "report_rows", arguments: {}, save: "rows" },
          { do: "text", chunks: ["Saved ${rows.rows.length} rows."] },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const done = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.equal(done.result.stopReason, "end_turn")
  const said = done.notes
    .map((note) => note.params.update.content?.text)
    .filter((text) => typeof text === "string" && text.startsWith("Saved"))
  assert.equal(said.length, 1)
  assert.doesNotMatch(said[0], /\$\{/)
})

test("a scenario tool selects its server in both ACP metadata and actual dispatch", async () => {
  const { runSteps } = await import("./scripted-scenario.mjs")
  const step = {
    do: "tool",
    server: "nessa-agents",
    tool: "create_thread",
    arguments: {},
  }
  const parsed = parseScenario({ turns: [{ steps: [step] }] })
  assert.deepEqual(parsed.turns[0].steps, [step])
  for (const agent of ["claude", "codex"]) {
    const updates = []
    let selected
    const outcome = await runSteps(parsed.turns[0].steps, {
      agent,
      cancelled: () => false,
      openCall: () => undefined,
      toolId: () => "call",
      clearCall: () => {},
      update: (frame) => updates.push(frame),
      callTool: async (args, server) => {
        selected = { args, server }
        return { content: [] }
      },
    })
    assert.equal(outcome.stopReason, "end_turn")
    assert.equal(selected.server, "nessa-agents")
    assert.equal(selected.args.name, "create_thread")
    if (agent === "claude")
      assert.equal(
        updates[0]._meta.claudeCode.toolName,
        "mcp__nessa-agents__create_thread",
      )
    else assert.equal(updates[0].rawInput.server, "nessa-agents")
  }
  assert.throws(() =>
    parseScenario({ turns: [{ steps: [{ ...step, server: "bad/server" }] }] }),
  )
})

test("the scripted process refuses an absent selected server instead of calling mcptest", async () => {
  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "tool", server: "nessa-agents", tool: "report_rows", arguments: {} },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const result = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.match(result.error.message, /no nessa-agents server/)
})

test("a saving tool step with keepErrors keeps an error's structuredContent instead of failing", async () => {
  for (const bad of [{ keepErrors: false, save: "r" }, { keepErrors: true }])
    assert.throws(
      () =>
        parseScenario({
          turns: [{ steps: [{ do: "tool", tool: "x", arguments: {}, ...bad }] }],
        }),
      /keepErrors is true, on a tool step that saves/,
    )
  const refused = {
    isError: true,
    content: [{ type: "text", text: "not_on_screen" }],
    structuredContent: { error: "not_on_screen" },
  }
  const run = (extra) => {
    const updates = []
    const parsed = parseScenario({
      turns: [
        {
          steps: [
            { do: "tool", tool: "x", arguments: {}, save: "r", ...extra },
            { do: "text", chunks: ["said ${r.error}"] },
            { do: "end" },
          ],
        },
      ],
    })
    return runSteps(parsed.turns[0].steps, {
      agent: "claude",
      cancelled: () => false,
      openCall: () => undefined,
      toolId: () => "call",
      clearCall: () => {},
      update: (frame) => updates.push(frame),
      messageId: () => "m",
      callTool: async () => refused,
    }).then((outcome) => ({ outcome, updates }))
  }
  const failed = await run({})
  assert.match(failed.outcome.fail, /x failed: not_on_screen/)
  const kept = await run({ keepErrors: true })
  assert.equal(kept.outcome.stopReason, "end_turn")
  assert.ok(
    kept.updates.some((frame) => JSON.stringify(frame).includes("said not_on_screen")),
  )
})

test("a tool step with times makes that many calls at once and saves every result", async () => {
  assert.throws(
    () =>
      parseScenario({
        turns: [{ steps: [{ do: "tool", tool: "x", arguments: {}, times: 1 }] }],
      }),
    /times is a whole number from 2/,
  )
  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "tool", tool: "report_rows", arguments: {}, save: "rows", times: 3 },
          { do: "text", chunks: ["Saved ${rows.length} results."] },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const done = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.equal(done.result.stopReason, "end_turn")
  const calls = new Set(
    done.notes
      .map((note) => note.params.update)
      .filter((update) => update.sessionUpdate === "tool_call")
      .map((update) => update.toolCallId),
  )
  assert.equal(calls.size, 3, "each call is announced on its own")
  const said = done.notes
    .map((note) => note.params.update.content?.text)
    .filter((text) => typeof text === "string" && text.startsWith("Saved"))
  assert.deepEqual(said, ["Saved 3 results."])
})

test("a tool step with a title announces the call under it", async () => {
  assert.throws(
    () =>
      parseScenario({
        turns: [{ steps: [{ do: "tool", tool: "x", arguments: {}, title: " " }] }],
      }),
    /a title is a non-empty string/,
  )
  const title = 'Search "site:github.com/nessalabs/nessa-agent/issues"'
  const agent = start("claude", {
    turns: [
      {
        steps: [
          { do: "tool", tool: "report_rows", arguments: {}, title },
          { do: "tool", tool: "report_rows", arguments: {}, title, times: 2 },
          { do: "tool", tool: "report_rows", arguments: {} },
          { do: "end" },
        ],
      },
    ],
  })
  await agent.request("initialize", {})
  const sessionId = (await agent.request("session/new", claudeOpen)).result.sessionId
  const done = await agent.request("session/prompt", { sessionId, prompt: [] })
  assert.equal(done.result.stopReason, "end_turn")
  const titles = done.notes
    .map((note) => note.params.update)
    .filter((update) => update.sessionUpdate === "tool_call")
    .map((update) => update.title)
  assert.deepEqual(titles, [title, title, title, "report_rows"])
})

test("the stress check's scenario is one the agent runs, its trace calling tools the server has", async () => {
  const { stressScenario, TRACE_CALLS } = await import("./scenarios/stress.mjs")
  const { TOOLS } = await import("./server.mjs")
  // A scenario the agent refuses ends its process before the first turn,
  // which the stress check only sees as a conversation that cannot open.
  assert.doesNotThrow(() => parseScenario(stressScenario()))
  for (const call of TRACE_CALLS) assert.ok(Object.hasOwn(TOOLS, call.tool), call.tool)
})

test("a turn that names the credentials is told the GitHub sign-in as fingerprints", async (t) => {
  const scenario = {
    turns: [
      {
        steps: [
          {
            do: "text",
            chunks: ["token=${credentials.githubToken} git=${credentials.gitPassword}"],
          },
          { do: "end" },
        ],
      },
    ],
  }
  const home = mkdtempSync(join(tmpdir(), "scripted-scenario-home-"))
  t.after(() => rmSync(home, { recursive: true, force: true }))
  // No user or system git config of this machine answers for github.com.
  const bare = {
    HOME: home,
    XDG_CONFIG_HOME: home,
    GIT_CONFIG_NOSYSTEM: "1",
    GH_TOKEN: "",
  }
  // As the gateway hands a signed-in agent its sign-in (`github/infrastructure/launch.rs`).
  const signedIn = {
    ...bare,
    GH_TOKEN: "ghu_scripted",
    GIT_CONFIG_COUNT: "2",
    GIT_CONFIG_KEY_0: "credential.https://github.com.helper",
    GIT_CONFIG_VALUE_0: "",
    GIT_CONFIG_KEY_1: "credential.https://github.com.helper",
    GIT_CONFIG_VALUE_1:
      '!f() { test "$1" = get && test -n "$GH_TOKEN" && echo username=x-access-token && echo "password=$GH_TOKEN"; }; f',
  }
  const said = async (env) => {
    const agent = start("claude", scenario, env)
    const opened = await agent.request("session/new", claudeOpen)
    const turn = await agent.request("session/prompt", {
      sessionId: opened.result.sessionId,
      prompt: [{ type: "text", text: "who" }],
    })
    agent.child.stdin.end()
    assert.equal(await exited(agent.child, 5000), true)
    assert.deepEqual(turn.result, { stopReason: "end_turn" })
    return turn.notes.map((note) => note.params?.update?.content?.text ?? "").join("")
  }
  const print = createHash("sha256").update("ghu_scripted").digest("hex").slice(0, 16)
  assert.equal(await said(signedIn), `token=${print} git=${print}`)
  assert.equal(await said(bare), "token=none git=none")
})

test("a run step runs the scenario's fixed script in the session's folder and takes nothing from the prompt", async () => {
  const parsed = parseScenario({
    turns: [
      {
        steps: [
          { do: "run", script: "pwd; echo second >&2; exit 3", save: "ran" },
          { do: "text", chunks: ["${ran.code}:${ran.stdout}:${ran.stderr}"] },
        ],
      },
    ],
  })
  const folder = realpathSync(mkdtempSync(join(tmpdir(), "scripted-run-")))
  try {
    const said = []
    const outcome = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map([["session", { cwd: folder }]]),
      cancelled: () => false,
      messageId: () => "m",
      update: (frame) => said.push(frame),
    })
    assert.equal(outcome.stopReason, "end_turn")
    assert.equal(said[0].content.text, `3:${folder}\n:second\n`)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
  for (const script of ["", "echo ${prompt.text}", 1])
    assert.throws(
      () => parseScenario({ turns: [{ steps: [{ do: "run", script, save: "ran" }] }] }),
      /fixed text/,
    )
  assert.throws(() =>
    parseScenario({ turns: [{ steps: [{ do: "run", script: "true" }] }] }),
  )
})

test("a write step saves text under the session's folder and refuses a path that leaves it", async () => {
  const parsed = parseScenario({
    turns: [
      {
        steps: [
          { do: "write", path: "out/plan.md", text: "# ${prompt.text}\n" },
          { do: "text", chunks: ["done"] },
        ],
      },
    ],
  })
  const folder = mkdtempSync(join(tmpdir(), "scripted-write-"))
  try {
    const said = []
    const outcome = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map([
        ["session", { cwd: folder }],
        ["prompt", { text: "Plan" }],
      ]),
      cancelled: () => false,
      messageId: () => "m",
      update: (frame) => said.push(frame),
    })
    assert.equal(outcome.stopReason, "end_turn")
    assert.equal(readFileSync(join(folder, "out/plan.md"), "utf8"), "# Plan\n")
    assert.equal(said.length, 1)
    const unopened = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map(),
      cancelled: () => false,
      messageId: () => "m",
      update: () => {},
    })
    assert.match(unopened.fail, /folder the session was opened in/)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
  for (const path of ["../x", "/etc/x", "a/../b", "./a", "", "a//b"])
    assert.throws(
      () => parseScenario({ turns: [{ steps: [{ do: "write", path, text: "x" }] }] }),
      /inside the session's folder/,
    )
  assert.throws(() =>
    parseScenario({ turns: [{ steps: [{ do: "write", path: "a", text: 1 }] }] }),
  )
  assert.throws(() =>
    parseScenario({
      turns: [{ steps: [{ do: "write", path: "a", text: "x", mode: 1 }] }],
    }),
  )
})

test("an edit step writes the new text and reports one completed edit call with its diff", async () => {
  const parsed = parseScenario({
    turns: [
      {
        steps: [
          { do: "edit", path: "src/a.ts", oldText: "a\nb\n", newText: "a\nB\n" },
          { do: "edit", path: "src/new.ts", oldText: null, newText: "fresh\n" },
        ],
      },
    ],
  })
  const folder = mkdtempSync(join(tmpdir(), "scripted-edit-"))
  try {
    const said = []
    let next = 0
    const outcome = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map([["session", { cwd: folder }]]),
      cancelled: () => false,
      messageId: () => "m",
      toolId: () => `call-${(next += 1)}`,
      update: (frame) => said.push(frame),
    })
    assert.equal(outcome.stopReason, "end_turn")
    assert.equal(readFileSync(join(folder, "src/a.ts"), "utf8"), "a\nB\n")
    assert.equal(readFileSync(join(folder, "src/new.ts"), "utf8"), "fresh\n")
    assert.deepEqual(said, [
      {
        sessionUpdate: "tool_call",
        toolCallId: "call-1",
        title: "Edit src/a.ts",
        kind: "edit",
        status: "completed",
        locations: [{ path: join(folder, "src/a.ts") }],
        content: [
          {
            type: "diff",
            path: join(folder, "src/a.ts"),
            oldText: "a\nb\n",
            newText: "a\nB\n",
          },
        ],
      },
      {
        sessionUpdate: "tool_call",
        toolCallId: "call-2",
        title: "Edit src/new.ts",
        kind: "edit",
        status: "completed",
        locations: [{ path: join(folder, "src/new.ts") }],
        content: [
          {
            type: "diff",
            path: join(folder, "src/new.ts"),
            oldText: null,
            newText: "fresh\n",
          },
        ],
      },
    ])
    const unopened = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map(),
      cancelled: () => false,
      messageId: () => "m",
      toolId: () => "x",
      update: () => {},
    })
    assert.match(unopened.fail, /folder the session was opened in/)
    const cancelled = await runSteps(parsed.turns[0].steps, {
      agent: "claude",
      saved: new Map([["session", { cwd: folder }]]),
      cancelled: () => true,
      messageId: () => "m",
      toolId: () => "x",
      update: () => assert.fail("a cancelled turn reports no edit"),
    })
    assert.equal(cancelled.stopReason, "cancelled")
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
  for (const path of ["../x", "/etc/x", "a/../b", "./a", "", "a//b"])
    assert.throws(
      () =>
        parseScenario({
          turns: [{ steps: [{ do: "edit", path, oldText: null, newText: "x" }] }],
        }),
      /inside the session's folder/,
    )
  for (const bad of [
    { oldText: 1, newText: "x" },
    { oldText: null, newText: null },
    { oldText: "x".repeat(40_000), newText: "y".repeat(40_000) },
  ])
    assert.throws(
      () => parseScenario({ turns: [{ steps: [{ do: "edit", path: "a", ...bad }] }] }),
      /an edit's oldText/,
    )
  assert.throws(() =>
    parseScenario({ turns: [{ steps: [{ do: "edit", path: "a", newText: "x" }] }] }),
  )
})

test("a plan step sends the plan's statuses as one ACP plan update", async () => {
  const sent = []
  const [step] = parseScenario({
    turns: [{ steps: [{ do: "plan", steps: ["completed", "in_progress", "pending"] }] }],
  }).turns[0].steps
  const outcome = await runSteps([step], {
    agent: "claude",
    sessionId: "s",
    saved: new Map(),
    update: (frame) => sent.push(frame),
    cancelled: () => false,
    messageId: () => "m",
  })
  assert.equal(outcome.stopReason, "end_turn")
  assert.deepEqual(
    sent.map((frame) => [
      frame.sessionUpdate,
      frame.entries.map((entry) => entry.status),
    ]),
    [["plan", ["completed", "in_progress", "pending"]]],
  )
  assert.throws(
    () => parseScenario({ turns: [{ steps: [{ do: "plan", steps: ["done"] }] }] }),
    /a plan's steps/,
  )
})

test("a question sends ACP's form elicitation and keeps what came back", async () => {
  const question = {
    do: "question",
    message: "Two things",
    fields: [
      {
        key: "where",
        prompt: "Where?",
        options: [
          { value: "staging", label: "Staging" },
          { value: "production", label: "Production" },
        ],
      },
      { key: "when", prompt: "When?", options: [{ value: "today", label: "Today" }] },
    ],
    save: "asked",
  }
  const { turns } = parseScenario({
    turns: [
      { steps: [question, { do: "text", chunks: ["Got ${asked}"] }, { do: "end" }] },
    ],
  })
  const asked = []
  const said = []
  const ctx = (reply) => ({
    sessionId: "s1",
    cancelled: () => false,
    update: (frame) => said.push(JSON.stringify(frame)),
    messageId: () => "m1",
    requestQuestion: async (params) => {
      asked.push(params)
      return reply()
    },
  })
  const accepted = { action: "accept", content: { where: "staging", when: "today" } }
  assert.deepEqual(
    await runSteps(
      turns[0].steps,
      ctx(() => accepted),
    ),
    {
      stopReason: "end_turn",
    },
  )
  assert.deepEqual(asked[0], {
    sessionId: "s1",
    mode: "form",
    message: "Two things",
    requestedSchema: {
      type: "object",
      properties: {
        where: {
          type: "string",
          description: "Where?",
          oneOf: [
            { const: "staging", title: "Staging" },
            { const: "production", title: "Production" },
          ],
        },
        when: {
          type: "string",
          description: "When?",
          oneOf: [{ const: "today", title: "Today" }],
        },
      },
    },
  })
  assert.ok(said.some((frame) => frame.includes("staging") && frame.includes("today")))
  const failed = await runSteps(
    turns[0].steps,
    ctx(() => {
      throw new Error("no answer")
    }),
  )
  assert.equal(failed.fail, "no answer")
  for (const bad of [
    { ...question, fields: [] },
    { ...question, message: "" },
    { ...question, fields: [question.fields[0], question.fields[0]] },
    { ...question, fields: [{ ...question.fields[0], options: [] }] },
    { ...question, save: "no spaces" },
  ])
    assert.throws(() => parseScenario({ turns: [{ steps: [bad, { do: "end" }] }] }))
})
