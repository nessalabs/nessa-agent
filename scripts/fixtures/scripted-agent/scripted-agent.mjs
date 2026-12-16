#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process"
import { createHash, randomUUID } from "node:crypto"
import {
  appendFileSync,
  mkdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs"
import { isAbsolute, join } from "node:path"
import { createInterface } from "node:readline"
import { parseArgs } from "node:util"

import {
  AGENTS,
  ANTIGRAVITY_TIER,
  CLAUDE_CALL_ID,
  antigravityUsage,
  SCENARIO_AGENTS,
  callFrames,
  configOptions,
  initialOptions,
  initializeResult,
  STEERS,
  KIRO_AGENTS,
  kiroSession,
  recordedArguments,
  recording,
  setOption,
} from "./scripted-frames.mjs"
import {
  promptArguments,
  promptSource,
  promptFiles,
  promptImages,
  promptText,
  runSteps,
  turnFor,
  parseScenario,
  ScriptedAuthenticationRequired,
  ScriptedSignInExpired,
  ScriptedUsageLimitError,
} from "./scripted-scenario.mjs"
import { callModel, codexConfigFile, modelEndpoint, print } from "./scripted-model.mjs"

const SERVER = "mcptest"
const CHILD_OUTLIVES_INPUT = "[a child outlives the gateway]"

const MCP_DEADLINE_MS = 10_000

let parsed
try {
  parsed = parseArgs({
    args: process.argv.slice(2),
    options: {
      scenario: { type: "string" },
      "native-context-directory": { type: "string" },
      "native-context-workspace": { type: "string" },
      refusals: { type: "string" },
      "holds-asks": { type: "boolean" },
      "output-format": { type: "string" },
    },
    allowPositionals: true,
  })
} catch (error) {
  process.stderr.write(`scripted-agent: ${error.message}\n`)
  process.exit(2)
}
const {
  values: {
    scenario: scenarioPath,
    "native-context-directory": nativeDirectoryArgument,
    "native-context-workspace": nativeWorkspaceArgument,
    refusals: refusalsDirectory,
    "holds-asks": holdsAsks = false,
  },
  positionals,
} = parsed
const [agent, tool, ...rest] = positionals
if (agent === "antigravity" && positionals.length > 1 && positionals.at(-1) === "usage") {
  if (parsed.values["output-format"] !== "json") {
    process.stderr.write("scripted-agent: agy usage answers only --output-format json\n")
    process.exit(2)
  }
  process.stdout.write(`${JSON.stringify(antigravityUsage(Date.now()))}\n`)
  process.exit(0)
}
if (
  !(scenarioPath ? SCENARIO_AGENTS : AGENTS).includes(agent) ||
  rest.length > 0 ||
  (scenarioPath ? tool !== undefined : !tool)
) {
  process.stderr.write(
    `usage: scripted-agent.mjs ${AGENTS.join("|")} <tool>\n       scripted-agent.mjs ${SCENARIO_AGENTS.join("|")} --scenario <file>\n`,
  )
  process.exit(2)
}
function once(make) {
  let made = null
  return () => {
    made ??= (() => {
      try {
        return { value: make() }
      } catch (error) {
        return { error }
      }
    })()
    if (made.error) throw made.error
    return made.value
  }
}

const processModel = once(() =>
  agent === "codex"
    ? modelEndpoint("codex", process.env, { config: codexConfigFile(process.env) })
    : null,
)
let nativeContext = null
if (nativeDirectoryArgument !== undefined || nativeWorkspaceArgument !== undefined) {
  try {
    if (
      agent !== "claude" ||
      !nativeDirectoryArgument ||
      !nativeWorkspaceArgument ||
      !isAbsolute(nativeDirectoryArgument) ||
      !isAbsolute(nativeWorkspaceArgument)
    )
      throw new Error("native context options require Claude and two absolute paths")
    const workspace = realpathSync(nativeWorkspaceArgument)
    if (!statSync(workspace).isDirectory())
      throw new Error("the native context workspace must be a directory")
    mkdirSync(nativeDirectoryArgument, { recursive: true, mode: 0o700 })
    nativeContext = { directory: realpathSync(nativeDirectoryArgument), workspace }
  } catch (error) {
    process.stderr.write(`scripted-agent: ${error.message}\n`)
    process.exit(2)
  }
}

function refuses(what) {
  if (!refusalsDirectory) return false
  try {
    statSync(join(refusalsDirectory, `${agent}.${what}`))
    return true
  } catch {
    return false
  }
}

class MissingNativeContext extends Error {
  constructor() {
    super("Resource not found")
  }
}

function focusedNativeWorkspace(cwd) {
  if (!nativeContext || typeof cwd !== "string" || !isAbsolute(cwd)) return false
  try {
    return realpathSync(cwd) === nativeContext.workspace
  } catch {
    return false
  }
}

function nativeMarker(sessionId) {
  const digest = createHash("sha256").update(sessionId).digest("hex")
  return join(nativeContext.directory, `${digest}.used`)
}

function nativeEvent(method, sessionId, outcome) {
  appendFileSync(
    join(nativeContext.directory, "events.jsonl"),
    `${JSON.stringify({ method, sessionId, outcome })}\n`,
    { mode: 0o600 },
  )
}

function nativeHistoryExists(sessionId) {
  try {
    return readFileSync(nativeMarker(sessionId), "utf8") === sessionId
  } catch (error) {
    if (error.code === "ENOENT") return false
    throw error
  }
}

function recordNativePrompt(sessionId, session) {
  if (!session.nativeContext) return
  const marker = nativeMarker(sessionId)
  const temporary = `${marker}.${process.pid}.tmp`
  try {
    writeFileSync(temporary, sessionId, { mode: 0o600 })
    renameSync(temporary, marker)
  } finally {
    rmSync(temporary, { force: true })
  }
  nativeEvent("session/prompt", sessionId, "accepted")
}

let scenario = null
if (scenarioPath) {
  let file
  try {
    file = JSON.parse(readFileSync(scenarioPath, "utf8"))
  } catch (error) {
    process.stderr.write(`scripted-agent: ${error.message}\n`)
    process.exit(2)
  }
  try {
    scenario = parseScenario(file)
  } catch (error) {
    process.stderr.write(`scripted-agent: ${error.message}\n`)
    process.exit(2)
  }
}

const send = (message) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`)
const failure = (id, code, message, data) =>
  send({ id, error: { code, message, ...(data ? { data } : {}) } })

const STOP_GRACE_MS = 2_000

const standIns = new Map()

let stopping = false
async function stop() {
  if (stopping) return
  stopping = true
  await Promise.all(
    [...standIns].map(async ([child, ended]) => {
      child.kill("SIGTERM")
      const timer = setTimeout(() => child.kill("SIGKILL"), STOP_GRACE_MS)
      await ended
      clearTimeout(timer)
    }),
  )
  process.exit(0)
}

process.stdout.on("error", stop)

function mcpClient({ command, args, env }) {
  if (stopping) throw new Error("the agent is stopping")
  const child = spawn(command, args, {
    env: {
      ...process.env,
      ...Object.fromEntries((env ?? []).map((e) => [e.name, e.value])),
    },
    stdio: ["pipe", "pipe", "inherit"],
  })
  standIns.set(
    child,
    new Promise((ended) => {
      child.once("exit", ended)
      child.once("error", ended)
    }),
  )
  const waiting = new Map()
  let next = 1
  let ended = null
  const end = (why) => {
    ended ??= why
    for (const { reject } of waiting.values()) reject(new Error(ended))
    waiting.clear()
  }
  child.on("error", (error) => end(`the stand-in did not start: ${error.message}`))
  child.on("exit", (code) => end(`the stand-in exited (${code})`))
  child.stdin.on("error", (error) => end(`the stand-in's input closed: ${error.message}`))
  createInterface({ input: child.stdout }).on("line", (line) => {
    let message
    try {
      message = JSON.parse(line)
    } catch {
      return
    }
    const wait = waiting.get(message.id)
    if (!wait) return
    waiting.delete(message.id)
    if (message.error) wait.reject(new Error(message.error.message))
    else wait.resolve(message.result)
  })
  const write = (message) =>
    child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`)
  return {
    request: (method, params) =>
      new Promise((resolve, reject) => {
        if (ended) return reject(new Error(ended))
        const id = next++
        const timer = setTimeout(() => {
          waiting.delete(id)
          reject(
            new Error(
              `the stand-in did not answer ${method} within ${MCP_DEADLINE_MS} ms`,
            ),
          )
        }, MCP_DEADLINE_MS)
        const settle = (then) => (value) => {
          clearTimeout(timer)
          then(value)
        }
        waiting.set(id, { resolve: settle(resolve), reject: settle(reject) })
        write({ id, method, params })
      }),
    notify: (method, params) => write({ method, params }),
    close: () => child.kill("SIGTERM"),
  }
}

const mcpHandshake = JSON.parse(
  readFileSync(new URL("../../agents/mcp-clients.json", import.meta.url), "utf8"),
).agents[agent]

async function connect(server) {
  const client = mcpClient(server)
  try {
    const { protocolVersion } = await client.request("initialize", {
      protocolVersion: mcpHandshake.asks,
      capabilities: {},
      clientInfo: { name: "scripted-agent", version: "0.1.0" },
    })
    if (mcpHandshake.accepts !== "any" && !mcpHandshake.accepts.includes(protocolVersion))
      throw new Error(
        `MCP server ${server.name}: Server's protocol version is not supported: ${protocolVersion}`,
      )
  } catch (error) {
    client.close()
    throw error
  }
  client.notify("notifications/initialized", {})
  return client
}

const sessions = new Map()

function sessionOf(sessionId) {
  const session = sessions.get(sessionId)
  if (!session) throw new Error(`no session ${sessionId}`)
  return session
}

async function openSession(params, sessionId, opening) {
  const values = initialOptions(agent, process.env, params)
  const names = (params.mcpServers ?? []).map((server) => server.name)
  const twice = names.findIndex((name, index) => names.indexOf(name) !== index)
  if (twice !== -1)
    throw new Error(
      !names[twice]
        ? "two MCP servers with no name"
        : `two MCP servers named ${names[twice]}`,
    )
  const servers = new Map()
  try {
    for (const server of params.mcpServers ?? [])
      servers.set(server.name, await connect(server))
  } catch (error) {
    for (const client of servers.values()) client.close()
    throw error
  }
  sessions.set(sessionId, {
    values,
    servers,
    model: sessionModel(params),
    prompt: null,
    recorded: false,
    nativeContext: focusedNativeWorkspace(params.cwd),
    opened: {
      id: sessionId,
      opening,
      cwd: typeof params.cwd === "string" ? params.cwd : "",
      systemPrompt:
        typeof params._meta?.systemPrompt === "string" ? params._meta.systemPrompt : "",
      accountFolder: accountFolder(agent, process.env),
      signIns: signIns(process.env),
      signInTails: signInTails(process.env),
    },
  })
  if (agent === "kiro") return { sessionId, ...kiroSession(values) }
  if (agent === "antigravity")
    return {
      sessionId,
      configOptions: configOptions(agent, values),
      _meta: { antigravity: { tier: ANTIGRAVITY_TIER } },
    }
  return { sessionId, configOptions: configOptions(agent, values) }
}

function accountFolder(agentName, env) {
  const variable = {
    claude: "CLAUDE_CONFIG_DIR",
    codex: "CODEX_HOME",
  }[agentName]
  return (variable && env[variable]) || "default"
}

function signInNames(env) {
  return Object.keys(env)
    .filter((name) => /_(KEY|TOKEN)$/.test(name) && env[name])
    .sort()
}

function signIns(env) {
  const names = signInNames(env)
  return names.length ? names.join(",") : "none"
}

function signInTails(env) {
  const tails = signInNames(env).map((name) => `${name}:${env[name].slice(-4)}`)
  return tails.length ? tails.join(",") : "none"
}

function sessionModel(params) {
  if (agent === "claude")
    return once(() =>
      modelEndpoint("claude", process.env, {
        settings: params?._meta?.claudeCode?.options?.settings,
      }),
    )
  return processModel
}

const handlers = {
  initialize: (params) => {
    canAsk = params?.clientCapabilities?.elicitation?.form !== undefined
    return initializeResult(agent)
  },

  "session/new": async (params) => {
    if (refuses("session-new")) throw new ScriptedAuthenticationRequired()
    const id =
      agent === "opencode" ? `ses_${randomUUID().replaceAll("-", "")}` : randomUUID()
    const opened = await openSession(params, id, "session/new")
    if (focusedNativeWorkspace(params.cwd))
      nativeEvent("session/new", opened.sessionId, "opened")
    if (agent === "opencode")
      send({
        method: "session/update",
        params: {
          sessionId: id,
          update: { sessionUpdate: "available_commands_update", availableCommands: [] },
        },
      })
    return opened
  },

  "session/resume": async (params) => {
    if (refuses("session-resume")) throw new Error("Internal error")
    if (typeof params.sessionId !== "string" || params.sessionId === "")
      throw new Error("session/resume names no session")
    if (sessions.has(params.sessionId))
      throw new Error(`session ${params.sessionId} is already open`)
    const focused = focusedNativeWorkspace(params.cwd)
    if (focused && !nativeHistoryExists(params.sessionId)) {
      nativeEvent("session/resume", params.sessionId, "missing")
      throw new MissingNativeContext()
    }
    const opened = await openSession(params, params.sessionId, "session/resume")
    if (focused) nativeEvent("session/resume", params.sessionId, "restored")
    return opened
  },

  "session/set_config_option": ({ sessionId, configId, value }) => {
    const session = sessionOf(sessionId)
    if (configId === "model" && refuses("model")) throw new Error("Internal error")
    const values = setOption(agent, session.values, configId, value)
    if (!values) throw new Error(`no config option ${configId}`)
    session.values = values
    return { configOptions: configOptions(agent, values) }
  },

  "session/set_mode": ({ sessionId, modeId }) => {
    if (agent !== "kiro") throw new Error("session/set_mode is Kiro's")
    const session = sessionOf(sessionId)
    const values = setOption(agent, session.values, "mode", modeId)
    if (!values) throw new Error(`Kiro offers no agent ${modeId}`)
    const elsewhere = refuses("mode-elsewhere")
      ? KIRO_AGENTS.find((each) => each !== modeId && each !== session.values.mode)
      : undefined
    session.values = elsewhere ? setOption(agent, values, "mode", elsewhere) : values
    send({
      method: "session/update",
      params: {
        sessionId,
        update: {
          sessionUpdate: "current_mode_update",
          currentModeId: session.values.mode,
        },
      },
    })
    return {}
  },

  "session/prompt": async (params) =>
    scenario ? scenarioTurn(params) : recordedTurn(params),

  "_session/steering": (params) => steer(params),
}

function steer({ sessionId, prompt: blocks }) {
  if (!STEERS.has(agent)) throw new Error(`${agent} does not steer`)
  const session = sessionOf(sessionId)
  const text = promptText(blocks)
  const say = (words) =>
    send({
      method: "session/update",
      params: {
        sessionId,
        update: {
          sessionUpdate: "agent_message_chunk",
          content: { type: "text", text: words },
        },
      },
    })
  if (!session.prompt) {
    if (agent === "claude") return { outcome: "promptRequired", reason: "noRunningTurn" }
    setImmediate(() => say(`Detached: ${text}`))
    return { outcome: "startedNewTurn" }
  }
  session.prompt.steered = [...(session.prompt.steered ?? []), text]
  setImmediate(() => say(`Steered: ${text}`))
  return { outcome: "injected" }
}

async function recordedTurn({ sessionId }) {
  const session = sessionOf(sessionId)
  if (session.recorded) return idleTurn({ sessionId })
  const recorded = recording(agent)
  const args = recordedArguments(agent, recorded)
  const server = session.servers.get(SERVER)
  if (!server) throw new Error(`the session has no ${SERVER} server`)
  if (session.prompt) throw new Error(`session ${sessionId} is already in a prompt`)
  const prompt = { cancelled: false, waiters: [] }
  session.prompt = prompt
  const id =
    agent === "claude" ? `toolu_scripted_${randomUUID()}` : `exec-${randomUUID()}`
  const call = {
    name: tool,
    arguments: args,
    ...(agent === "claude" ? { _meta: { [CLAUDE_CALL_ID]: id } } : {}),
  }
  let result
  try {
    recordNativePrompt(sessionId, session)
    result = await server.request("tools/call", call)
  } catch (error) {
    if (prompt.cancelled) return { stopReason: "cancelled" }
    throw error
  } finally {
    session.prompt = null
  }
  if (prompt.cancelled) return { stopReason: "cancelled" }
  session.recorded = true
  const update = (frame) =>
    send({ method: "session/update", params: { sessionId, update: frame } })
  for (const frame of callFrames(agent, recorded, { id, tool, result })) update(frame)
  update({
    sessionUpdate: "agent_message_chunk",
    content: { type: "text", text: "DONE" },
  })
  return { stopReason: "end_turn" }
}

async function idleTurn({ sessionId }) {
  const session = sessionOf(sessionId)
  if (session.prompt) throw new Error(`session ${sessionId} is already in a prompt`)
  session.prompt = { cancelled: false, waiters: [] }
  try {
    recordNativePrompt(sessionId, session)
    send({
      method: "session/update",
      params: {
        sessionId,
        update: {
          sessionUpdate: "agent_message_chunk",
          content: { type: "text", text: "Noted." },
        },
      },
    })
    return { stopReason: "end_turn" }
  } finally {
    session.prompt = null
  }
}

const PERMISSION_DEADLINE_MS = 120_000

let canAsk = false

const QUESTION_DEADLINE_MS = 300_000

const replies = new Map()

function askGateway(state, { method, params, deadlineMs, late, failed }) {
  return new Promise((resolve, reject) => {
    if (state.cancelled) return reject(new Error("the turn was cancelled"))
    const id = `${method}-${randomUUID()}`
    let settled = false
    let timer
    const cancelled = () => finish(new Error("the turn was cancelled"))
    const finish = (error, result) => {
      if (settled) return
      settled = true
      clearTimeout(timer)
      replies.delete(id)
      state.waiters = (state.waiters ?? []).filter((wake) => wake !== cancelled)
      if (error) reject(error)
      else resolve(result)
    }
    if (!holdsAsks) timer = setTimeout(() => finish(new Error(late)), deadlineMs)
    state.waiters = [...(state.waiters ?? []), cancelled]
    replies.set(id, (message) =>
      message.error
        ? finish(new Error(message.error.message ?? failed))
        : finish(undefined, message.result),
    )
    send({ id, method, params })
  })
}

function credentialFacts(env = process.env) {
  const filled = spawnSync("git", ["credential", "fill"], {
    input: "protocol=https\nhost=github.com\n\n",
    env: {
      ...env,
      GIT_TERMINAL_PROMPT: "0",
      GIT_ASKPASS: "",
      SSH_ASKPASS: "",
      GIT_CONFIG_NOSYSTEM: "1",
      GIT_CONFIG_GLOBAL: "/dev/null",
    },
    encoding: "utf8",
    timeout: 10_000,
  })
  const password =
    filled.status === 0 ? /^password=(.*)$/m.exec(filled.stdout ?? "")?.[1] : undefined
  return {
    githubToken: print(env.GH_TOKEN),
    gitPassword: print(password),
  }
}

async function scenarioTurn({ sessionId, prompt: blocks }) {
  const session = sessionOf(sessionId)
  if (session.prompt) throw new Error(`session ${sessionId} is already in a prompt`)
  const text = promptText(blocks)
  if (text.includes(CHILD_OUTLIVES_INPUT))
    spawn("sleep", ["600"], { stdio: "ignore" }).unref()
  const matched = turnFor(scenario, text, blocks)
  if (!matched) throw new Error("the scenario does not answer this prompt")
  const state = { cancelled: false, waiters: [] }
  session.prompt = state
  const calls = new Map()
  const update = (frame) =>
    send({ method: "session/update", params: { sessionId, update: frame } })
  for (const leaked of session.leaked ?? [])
    update({
      sessionUpdate: "agent_message_chunk",
      content: { type: "text", text: `After Stop: ${leaked}` },
    })
  session.leaked = undefined
  try {
    recordNativePrompt(sessionId, session)
    const outcome = await runSteps(matched.steps, {
      agent,
      sessionId,
      saved: new Map([
        [
          "prompt",
          {
            text,
            id: randomUUID(),
            ...(/\$\{prompt\.arguments[.}]/.test(JSON.stringify(matched.steps))
              ? { arguments: promptArguments(text) }
              : {}),
            ...(JSON.stringify(matched.steps).includes("${prompt.source")
              ? { source: promptSource(text) }
              : {}),
            images: promptImages(blocks),
            files: promptFiles(blocks),
          },
        ],
        [
          "configuration",
          {
            model: agent === "kiro" ? session.values.mode : session.values.model,
            mode: session.values.mode,
          },
        ],
        ...(JSON.stringify(matched.steps).includes("${credentials.")
          ? [["credentials", credentialFacts()]]
          : []),
        ["session", session.opened],
      ]),
      cancelled: () => state.cancelled,
      untilCancelled: () =>
        state.cancelled
          ? Promise.resolve()
          : new Promise((resolve) => state.waiters.push(resolve)),
      untilCancelledOr: (ms) =>
        state.cancelled
          ? Promise.resolve()
          : new Promise((resolve) => {
              const timer = setTimeout(resolve, ms)
              state.waiters.push(() => {
                clearTimeout(timer)
                resolve()
              })
            }),
      accepted: () =>
        new Promise((resolve, reject) => {
          if (state.cancelled) return resolve()
          const id = `accept-${randomUUID()}`
          let settled = false
          let timer
          const finish = (error) => {
            if (settled) return
            settled = true
            clearTimeout(timer)
            replies.delete(id)
            state.waiters = state.waiters.filter((wake) => wake !== finish)
            if (error) reject(error)
            else resolve()
          }
          timer = setTimeout(
            () =>
              finish(new Error("the gateway did not queue the update before the pause")),
            10_000,
          )
          state.waiters.push(finish)
          replies.set(id, () => finish())
          send({ id, method: "session/accept", params: { sessionId } })
        }),
      mode: () => session.values.mode,
      update,
      requestPermission: (params) =>
        askGateway(state, {
          method: "session/request_permission",
          params,
          deadlineMs: PERMISSION_DEADLINE_MS,
          late: `the gateway did not answer the permission request within ${PERMISSION_DEADLINE_MS} ms`,
          failed: "the permission request failed",
        }),
      requestQuestion: (params) =>
        canAsk
          ? askGateway(state, {
              method: "elicitation/create",
              params,
              deadlineMs: QUESTION_DEADLINE_MS,
              late: `the gateway did not answer the question within ${QUESTION_DEADLINE_MS} ms`,
              failed: "the question failed",
            })
          : Promise.reject(new Error("the gateway does not take questions")),
      callTool: (args, name) => {
        const target = session.servers.get(name)
        if (!target) throw new Error(`the session has no ${name} server`)
        return target.request("tools/call", args)
      },
      runVersion: () => {
        const result = spawnSync(process.execPath, ["--version"], {
          cwd: session.opened.cwd,
          encoding: "utf8",
          timeout: MCP_DEADLINE_MS,
          maxBuffer: 1024,
        })
        if (result.error || result.status !== 0)
          throw new Error("the native Node version command failed")
        return { content: [{ type: "text", text: result.stdout.trim() }] }
      },
      messageId: () => `msg-${randomUUID()}`,
      toolId: () =>
        agent === "claude" ? `toolu_scripted_${randomUUID()}` : `exec-${randomUUID()}`,
      openCall: (name) => calls.get(name),
      rememberCall: (name, id) => calls.set(name, id),
      clearCall: (name) => calls.delete(name),
      model: (request, signal) => {
        const endpoint = session.model()
        if (!endpoint) throw new Error("this agent has no model endpoint in its launch")
        return callModel(endpoint, request, { signal })
      },
      credential: () => {
        const endpoint = session.model()
        if (!endpoint) throw new Error("this agent has no model endpoint in its launch")
        return endpoint.credential.current()
      },
    })
    if (outcome.fail) throw new Error(outcome.fail)
    return {
      stopReason: outcome.stopReason,
      ...(outcome.usage ? { usage: outcome.usage } : {}),
      ...(outcome.meta ? { _meta: outcome.meta } : {}),
    }
  } finally {
    session.prompt = null
  }
}

createInterface({ input: process.stdin })
  .on("line", async (line) => {
    let message
    try {
      message = JSON.parse(line)
    } catch {
      return
    }
    if (message.method === "session/cancel") {
      const prompt = sessions.get(message.params?.sessionId)?.prompt
      if (prompt) {
        if (agent === "claude" && prompt.steered?.length)
          sessions.get(message.params.sessionId).leaked = prompt.steered
        prompt.cancelled = true
        const waiting = prompt.waiters ?? []
        prompt.waiters = []
        for (const wake of waiting) wake()
      }
      return
    }
    if (message.id !== undefined && message.method === undefined) {
      const reply = replies.get(message.id)
      if (!reply) return
      replies.delete(message.id)
      reply(message)
      return
    }
    if (message.id === undefined || !message.method) return
    const handler = Object.hasOwn(handlers, message.method)
      ? handlers[message.method]
      : null
    if (!handler) return failure(message.id, -32601, `no method ${message.method}`)
    try {
      send({ id: message.id, result: await handler(message.params ?? {}) })
    } catch (error) {
      failure(
        message.id,
        error instanceof ScriptedAuthenticationRequired
          ? error.code
          : error instanceof MissingNativeContext
            ? -32002
            : -32603,
        error.message,
        error instanceof ScriptedUsageLimitError || error instanceof ScriptedSignInExpired
          ? error.data
          : undefined,
      )
    }
  })
  .on("close", stop)
