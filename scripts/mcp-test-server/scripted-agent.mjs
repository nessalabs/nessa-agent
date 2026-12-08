#!/usr/bin/env node
/**
 * A stdio ACP agent with no model, standing in for a harness under a real
 * gateway:
 *
 *   node scripted-agent.mjs codex|claude <tool>
 *   node scripted-agent.mjs codex|claude|opencode|kiro|antigravity|quokka --scenario <file>
 *
 * With `<tool>`, it answers the gateway's handshake as the harness pinned
 * for `<agent>` would. A session's first prompt makes one real call of the
 * test server's `<tool>`, with the recorded call's arguments, through the
 * stand-in the gateway gave it for `mcptest`, then reports that call in the
 * frames the harness was recorded sending (`scripted-frames.mjs`), says
 * DONE, and ends the turn. A later prompt, after that turn ended, answers
 * with text and calls nothing, so a message an app sends has an idle turn
 * to land in. A prompt after a cancelled first turn is still the recorded
 * call: the session has not completed one. That is the default: the recorded
 * claude and codex frames, so the checks that already run it keep their
 * behavior. The desktop's real-gateway check runs it with `--scripted`
 * (`verification/desktop/scripts/mcp-apps-gateway.mjs`), so what reaches the
 * window is the gateway's own projection of a recorded call, every run alike.
 *
 * With `--scenario`, a prompt runs that file's steps instead
 * (`scripted-scenario.mjs`): text, a permission and the answer's branch, an
 * MCP call (on `mcptest` or another server the session was given), a pause,
 * a failure, a wait for cancel, or the end of the turn. A session switched to
 * its full-access mode asks for no permission, as the harness does. The
 * handshake is still the harness's. A prompt the file does not answer fails
 * the turn. `quokka` is the test-only fixture agent (AGENT-002): a plain ACP
 * harness with no config options.
 *
 * With `--holds-asks`, a permission request or a question waits for its
 * answer as long as it takes, as a person's would, so a demo can leave one
 * open; without it each has a deadline and fails its turn after.
 *
 * With `--refusals <directory>`, a check can make this harness refuse what
 * a real one refuses, without a restart: while `<agent>.session-new` is in
 * the directory, `session/new` answers ACP's `-32000` Authentication
 * required, as a signed-out harness does; while `<agent>.session-resume` is
 * there, `session/resume` fails with a generic `-32603` Internal error, as a
 * harness that cannot carry its session on answers; while `<agent>.model` is
 * there, a `session/set_config_option` for the model fails with a generic
 * `-32603` Internal error and changes nothing, as Claude's harness answered
 * a model it would not take while a turn ran; while `kiro.mode-elsewhere` is
 * there, `session/set_mode` reports moving to a third Kiro agent before it
 * answers `{}`. Each file is read at the call.
 *
 * Paired --native-context-directory and --native-context-workspace absolute
 * paths opt one Claude workspace into native-history checks (#1164, C13).
 * New contexts have no saved marker until a prompt is accepted; resume of a
 * missing exact ID reports -32002. Other workspaces keep ordinary fixture
 * behavior. The run owns and removes this private directory. Its events.jsonl
 * holds method, sessionId and outcome only, never prompts or credentials.
 *
 * It keeps every stand-in it started for the session: the gateway's own
 * connection to the server, which the view's `resourceUri` and the app's
 * calls use, lives as long as the stand-in does. A stand-in that does not
 * answer within `MCP_DEADLINE_MS` fails what was waiting on it. When its input
 * closes or its output fails, it stops every stand-in and waits for each to
 * exit (`stop`) before it exits. Its design table is on #418. It reads no
 * credential; the check starts the gateway signed out (`startLocalGateway`'s
 * `signedOut`). A scenario turn that names `${credentials.githubToken}` or
 * `${credentials.gitPassword}` is told what GitHub sign-in this process was
 * started with (`credentialFacts`), as a fingerprint, never the token.
 *
 * Not replayed, on the recorded path: a harness's permission request for the
 * call. The recordings hold only `session/update` frames, so that path asks
 * for none. A scenario file can ask (`scripted-scenario.mjs`).
 *
 * Not from the recordings: where the call's `tools/call` names it. Claude's
 * harness puts the call's ACP `toolCallId` in its params'
 * `_meta["claudecode/toolUseId"]`, and the gateway's stand-in keeps the
 * result's `structuredContent` under that id for the SDK to attach to the call
 * (the SDK's `CALL_ID` in `stand_in.rs`, and its `forwarded.rs` tests; here
 * `CLAUDE_CALL_ID`). Codex's harness names no call id (no
 * `_meta["claudecode/toolUseId"]`), so its call is sent with no `_meta`. This
 * is the one value the replay takes from the real harness's MCP side, since
 * the recordings hold only the ACP frames.
 */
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
import { SERVER } from "./local-gateway.mjs"
import { CHILD_OUTLIVES_INPUT } from "./scenarios/stress.mjs"
import { callModel, codexConfigFile, modelEndpoint, print } from "./scripted-model.mjs"

/** How long an MCP request waits for its stand-in's answer. */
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
// The focused mode supplies native-existence evidence only. It never chooses
// whether the SDK may replace a context; the SDK's admission boundary does that.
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

/** Whether the check asked this harness to refuse `what` (`--refusals`). */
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
  // The native ID is data, never a path segment supplied by a caller.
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

/** How long a stopped stand-in has to exit before it is killed. */
const STOP_GRACE_MS = 2_000

/**
 * Every stand-in started, connected or still connecting, by its process, with
 * a promise taken at spawn that it has ended: its `exit`, by which it is
 * reaped (not `close`, which a process of its own holding its pipes can put
 * off forever), or an `error`, which a spawn that failed emits in place of
 * `exit` (a kill the system refuses also emits `error`, and ends the wait
 * though the process lives on; a stand-in of our own user never meets one).
 * One that has already ended has nothing left to wait for. Stopped when the
 * agent's input closes or its output fails.
 */
const standIns = new Map()

/** Set once a stop begins: the agent stops once, and starts no stand-in after. */
let stopping = false
/**
 * Stops every stand-in and waits for each to exit, killing one still running
 * after `STOP_GRACE_MS`; then exits 0, its stand-ins reaped (the tests of
 * a stand-in that ignores SIGTERM). A second stop while one is in progress
 * does nothing more, and a stand-in asked for meanwhile is not started
 * (`mcpClient`; the test of a session/new during the grace).
 */
async function stop() {
  if (stopping) return
  stopping = true
  await Promise.all(
    [...standIns].map(async ([child, ended]) => {
      // A failed spawn never has a pid, but until its `error` Node still holds
      // its process handle, so a kill then would signal the agent's process
      // group. A stop never comes first: it begins on an input or output
      // event, later than that `error`'s tick.
      child.kill("SIGTERM")
      const timer = setTimeout(() => child.kill("SIGKILL"), STOP_GRACE_MS)
      await ended
      clearTimeout(timer)
    }),
  )
  process.exit(0)
}

// A gateway that stops reading the agent leaves it nothing to do.
process.stdout.on("error", stop)

/**
 * One MCP server over a stand-in's stdio: `request(method, params)` resolves
 * with its result. Throws, starting nothing, once a stop has begun: the stop
 * has already chosen the stand-ins it waits for.
 */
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
  // A stand-in that stops reading fails what waits on it, rather than the agent.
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

/**
 * How the pinned build of the agent this one stands in for opens an MCP
 * connection: the revision it asks for and the answers it accepts, recorded
 * from the real binary (scripts/agents/record-mcp-clients.mjs).
 */
const mcpHandshake = JSON.parse(
  readFileSync(new URL("../agents/mcp-clients.json", import.meta.url), "utf8"),
).agents[agent]

/**
 * Starts and initializes the MCP server `server` (a `session/new` entry) the
 * way `agent`'s pinned client does, refusing an answer it would refuse; stops
 * it again if it does not initialize.
 */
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

/** The sessions by id: each one's options' values, and its MCP servers by name. */
const sessions = new Map()

/** The session `sessionId` names; throws for one this agent did not open. */
function sessionOf(sessionId) {
  const session = sessions.get(sessionId)
  if (!session) throw new Error(`no session ${sessionId}`)
  return session
}

/**
 * Opens a session as `sessionId` with `params`' options and MCP servers, each
 * started and initialized; none is kept if one fails.
 */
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
    // Where the harness was told to work, and the system prompt it was given
    // (Claude's `_meta.systemPrompt`), for a turn to say back (`${session.*}`).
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

/**
 * The account folder this process was launched with: the agent's own home
 * variable (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, the fixture's `QUOKKA_HOME`), or `default` when the launch
 * left it to the agent, so a check can say which account a turn ran on.
 */
function accountFolder(agentName, env) {
  const variable = {
    claude: "CLAUDE_CONFIG_DIR",
    codex: "CODEX_HOME",
    quokka: "QUOKKA_HOME",
  }[agentName]
  return (variable && env[variable]) || "default"
}

/**
 * The variables this process was handed that look like a sign-in (a name
 * ending in `_KEY` or `_TOKEN`), sorted and joined by commas, or `none`, so a
 * check can say no sign-in of the gateway's reached a launch on an account.
 */
function signInNames(env) {
  return Object.keys(env)
    .filter((name) => /_(KEY|TOKEN)$/.test(name) && env[name])
    .sort()
}

function signIns(env) {
  const names = signInNames(env)
  return names.length ? names.join(",") : "none"
}

/**
 * Each sign-in variable with the last four characters of its value, so a
 * test can tell which key a launch was handed without a whole key in its
 * output.
 */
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

  /**
   * The gateway carrying on a session it had before it restarted. This
   * process never saw it, so it opens it afresh under the same id, as a
   * harness whose history is on disk would answer: the prompt that follows
   * is what continues the work.
   */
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

/**
 * A message sent into the running turn, as the harness's adapter takes it.
 * Running: it is injected, and the turn says it read it. Idle: Claude's
 * adapter asks for a prompt; Codex's starts a turn of its own that no prompt
 * owns. Claude Code keeps a message it took while a cancel was on its way:
 * the next prompt of the session says it first.
 */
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

/**
 * The default turn: the session's first completed prompt is one recorded
 * call of `tool`, then DONE. A prompt after that is {@link idleTurn}. Loaded
 * here, not at startup, so a scenario run does not need the recording on disk.
 */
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
  // The call's id, chosen before the call: Claude's harness names the call
  // by it in the `tools/call`, and the frames below carry the same one.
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
    // A cancel decides the turn however the call settles.
    if (prompt.cancelled) return { stopReason: "cancelled" }
    throw error
  } finally {
    session.prompt = null
  }
  // Cancelled while the call was in flight: the turn ends so, and reports
  // nothing (the recordings hold no cancelled call). The stand-in may still
  // keep the call's result under its id, unreported, until the SDK's bound
  // of 32 kept results drops it or its grant goes
  // (docs/design/mcp-connections.md, Forwarded results, S9).
  if (prompt.cancelled) return { stopReason: "cancelled" }
  // Only a turn that ended is the session's recorded call. A cancel leaves
  // the next prompt as that call (`a cancel while the call is in flight`).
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

/**
 * A prompt after the session's recorded turn: text, and no tool call, so the
 * gateway can admit a message an app sends. It holds the prompt for the
 * turn, so a second one in flight is refused.
 */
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

/** How long a permission request waits for the gateway's answer. */
const PERMISSION_DEADLINE_MS = 120_000

/** Whether the gateway said it takes form questions, as a real agent reads `initialize`. */
let canAsk = false

/** How long a question waits for the person, through the gateway. */
const QUESTION_DEADLINE_MS = 300_000

/** Replies the gateway owes this agent, by the request id it sent. */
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

/**
 * The GitHub sign-in this process was started with, as a check can compare
 * it and no log can leak it: `githubToken` is the fingerprint of `GH_TOKEN`,
 * `gitPassword` that of the password git's own credential helpers give for
 * https://github.com from the variables alone; `none` where there is none.
 */
function credentialFacts(env = process.env) {
  const filled = spawnSync("git", ["credential", "fill"], {
    input: "protocol=https\nhost=github.com\n\n",
    // Only what the gateway gave: never this machine's own helpers, such
    // as a system-wide keychain helper.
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

/** One prompt of the scenario: the turn `prompt` matches, or a failure when none does. */
async function scenarioTurn({ sessionId, prompt: blocks }) {
  const session = sessionOf(sessionId)
  // A session started on another machine has none of the gateway's tool
  // servers, so a turn needs one only when a step calls it (`callTool`).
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
            // Read only by a turn that says them: any other prompt may quote
            // text that looks like arguments, as a fork's copied history does.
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
        // The model and the native permission mode the session runs this
        // turn at, as the gateway last set them.
        [
          "configuration",
          {
            model: agent === "kiro" ? session.values.mode : session.values.model,
            mode: session.values.mode,
          },
        ],
        // Asked only by a turn that says them: git is not run for every turn.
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
      // The worker answers this only after it has queued every update written
      // before it. The error is the answer: the method is not a product call.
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
      // The compact-review fixture runs only this fixed, credential-free command.
      // No arbitrary shell or scenario-supplied executable is introduced.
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
    return outcome.usage
      ? { stopReason: outcome.stopReason, usage: outcome.usage }
      : { stopReason: outcome.stopReason }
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
    // A cancel marks the session's prompt in flight, if there is one, and
    // wakes a step that is waiting for it. No notification is answered.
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
    // A reply to a permission request this agent sent. It has an id and no
    // method; a request from the gateway has both.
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
