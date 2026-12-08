/**
 * A real gateway for a live check: provisioned in a temporary `ci` namespace
 * of its own, with one agent runtime and the test MCP server configured as
 * `mcptest` (or the servers it is given), started on 127.0.0.1, and stopped
 * and removed again — its owner token with it. `live-check.mjs` and the
 * desktop's real-gateway checks (`verification/desktop/scripts/lib/gateway-stack.mjs`)
 * start theirs here.
 *
 * It uses whatever sign-in the agent already has on this machine, or, started
 * `signedOut`, none at all (`signedOutEnvironment`). It writes no credential
 * of its own beyond the gateway's owner token, which stays in the temporary
 * directory and is never printed.
 */
import { spawn, spawnSync } from "node:child_process"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
export const repoRoot = resolve(here, "../..")
/** The name the test server is configured under. */
export const SERVER = "mcptest"
/** The test MCP server itself. */
export const serverScript = join(here, "server.mjs")

/** The model each agent runs in a check against a local gateway, by agent. */
export const MODELS = {
  claude: "claude-sonnet-5",
  codex: "gpt-5.6-terra",
  opencode: "opencode/nemotron-3-ultra-free",
  kiro: "kiro_planner",
  antigravity: "gemini-4-neon",
}

/**
 * What a check asks the agent to do: call each of `tools` (`{ name, args }`,
 * `args` an object or undefined) once, in order, then reply DONE. Codex
 * defers MCP tools behind its tool search (#500), so the prompt does not
 * forbid the agent's own tools, only other tools of the server. The prompt
 * enforces nothing; what each check enforces is its own, and a harness may
 * run a tool without asking (Codex ran `review_rows`, which declares
 * `readOnlyHint`, unasked). The single-tool wording is the
 * prompt of the recorded turn in the SDK's Codex fixture
 * (`toolSearchTurn`), held to it by `local-gateway.test.mjs`.
 */
export function toolPrompt(tools) {
  if (tools.length === 0) throw new Error("toolPrompt needs at least one tool")
  // Arguments as JSON, a space after each top-level colon: `{"id": 2}`.
  const json = (args) =>
    `{${Object.entries(args)
      .map(([key, value]) => `${JSON.stringify(key)}: ${JSON.stringify(value)}`)
      .join(", ")}}`
  const call = ({ name, args }) =>
    args === undefined || Object.keys(args).length === 0
      ? `${name} (no arguments)`
      : `${name} with ${json(args)}`
  const find =
    `Use the tools of the "${SERVER}" MCP server. ` +
    "If they are not among the tools you were given, find them with your tool search."
  if (tools.length === 1)
    return (
      `${find} Call ${call(tools[0])} exactly once, and wait for its result. ` +
      "Call no other tool of that server. When it has returned, reply with DONE."
    )
  return (
    `${find} Call each of these exactly once, in this order, waiting for each result ` +
    `before the next: ${tools.map(call).join(", ")}. Call no other tool of that server. ` +
    `When all ${tools.length} have returned, reply with DONE.`
  )
}

/**
 * How to start `agent`'s harness: its argv, the model it runs, and a
 * directory to put first on its `PATH` (or `null`). `MCP_LIVE_HARNESSES`
 * names the directory holding `claude-acp/` and `codex-acp/`.
 */
export function agentCommand(agent) {
  const harnesses =
    process.env.MCP_LIVE_HARNESSES ?? join(repoRoot, "crates/nessa-sdk/harnesses")
  const entry = (name, path) => {
    const file = join(harnesses, name, "node_modules", path)
    if (!existsSync(file)) throw new Error(`no ${name} harness at ${file}`)
    return file
  }
  switch (agent) {
    case "claude": {
      const claudeAdapter = entry(
        "claude-acp",
        "@agentclientprotocol/claude-agent-acp/dist/index.js",
      )
      return {
        argv: [process.execPath, claudeAdapter],
        stagedRuntime: [claudeAdapter],
        semanticArgs: [],
        model: MODELS.claude,
        path: null,
      }
    }
    case "codex": {
      const codexAdapter = entry(
        "codex-acp",
        "@agentclientprotocol/codex-acp/dist/index.js",
      )
      return {
        argv: [process.execPath, codexAdapter],
        stagedRuntime: [codexAdapter],
        semanticArgs: [],
        model: MODELS.codex,
        path: join(harnesses, "codex-acp", "node_modules", ".bin"),
      }
    }
    case "opencode": {
      const binary = process.env.MCP_LIVE_OPENCODE
      if (!binary || !existsSync(binary))
        throw new Error("set MCP_LIVE_OPENCODE to an Opencode 1.18.31 binary")
      return {
        argv: [binary, "acp"],
        stagedRuntime: [],
        semanticArgs: ["acp"],
        model: MODELS.opencode,
        path: null,
      }
    }
    default:
      throw new Error(`unknown agent ${agent}`)
  }
}

/**
 * What a signed-out gateway is started with, over `NESSA_*`: this process's
 * `PATH` (`path` first, when given), `TMPDIR`, `RUST_LOG` and local OS-service addresses, and a `HOME` of
 * its own under `directory`, so neither a credential variable nor a sign-in
 * kept under the real home reaches it or the agent it starts. Built from
 * what it needs rather than by removing the credentials it might find.
 * `ANTHROPIC_API_KEY` is a placeholder: with no credential in the
 * environment, the gateway reads Claude's from the login keychain
 * (`crates/nessa-gateway/src/agents/infrastructure/agent_credentials.rs`).
 */
export function signedOutEnvironment(directory, path) {
  const kept = Object.fromEntries(
    ["TMPDIR", "RUST_LOG", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR"]
      .filter((name) => process.env[name] !== undefined)
      .map((name) => [name, process.env[name]]),
  )
  return {
    ...kept,
    PATH: path ? `${path}:${process.env.PATH}` : process.env.PATH,
    HOME: join(directory, "home"),
    ANTHROPIC_API_KEY: "signed-out-gateway-placeholder",
  }
}

/** How long a stop waits after SIGTERM, then after SIGKILL. */
export const STOP_GRACE_MS = 10_000
export const STOP_KILL_WAIT_MS = 5_000

/** A port on 127.0.0.1 that was free a moment ago. */
export function freePort() {
  return new Promise((done, fail) => {
    const server = createServer()
    server.once("error", fail)
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      server.close(() =>
        typeof address === "object" && address !== null
          ? done(address.port)
          : fail(new Error("no port was assigned")),
      )
    })
  })
}

/** The gateway binary: `explicit`, else `MCP_LIVE_NESSA`, else the debug build. */
export function gatewayExecutable(explicit, variables = process.env) {
  return explicit ?? variables.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa")
}

/**
 * Makes the gateway's workspace (and, signed out, its home) under
 * `directory`, and returns the environment it starts with.
 */
export function gatewayEnvironment(o, directory, stage) {
  mkdirSync(join(directory, "workspace"))
  if (o.signedOut) mkdirSync(join(directory, "home"))
  return {
    ...(o.signedOut
      ? signedOutEnvironment(directory, o.path)
      : {
          ...process.env,
          ...(o.path ? { PATH: `${o.path}:${process.env.PATH}` } : {}),
        }),
    ...o.environment,
    NESSA_STAGE: stage,
    NESSA_PORT: String(o.port),
    NESSA_DATA_DIR: directory,
    NESSA_INSTANCE: o.instance,
  }
}

/**
 * Provisions the gateway's owner with `nessa auth init --local`, through
 * `run` (`spawnSync` by default), and returns the owner token file's path.
 */
export function provisionOwner(executable, env, directory, run = runSync) {
  const token = join(directory, "owner.token")
  const init = run(
    executable,
    ["auth", "init", "--local", "--owner-token-file", token],
    env,
  )
  if (init.status !== 0) throw new Error(`provisioning failed: ${init.stderr}`)
  return token
}

function runSync(command, args, env) {
  return spawnSync(command, args, { env, encoding: "utf8" })
}

/** Wait up to `ms` for `child` to exit; whether it did. */
export async function exited(child, ms) {
  if (child.exitCode !== null || child.signalCode !== null) return true
  return Promise.race([
    new Promise((done) => child.once("exit", () => done(true))),
    // Unref'd: once the race is decided, the losing timer holds nothing open.
    sleep(ms, false, { ref: false }),
  ])
}

/**
 * Provisions and starts a gateway, and waits until it is healthy.
 *
 * @param {object} o
 * @param {string} [o.executable] explicit gateway CLI wrapper for a test-only composition
 * @param {string} o.agent the one agent configured, and selected
 * @param {number} o.port the gateway's port on 127.0.0.1
 * @param {string} o.instance the gateway instance's name
 * @param {string[]} o.agentArgv how the gateway starts the agent's harness
 *   (`agentCommand(agent).argv`, possibly wrapped). `stagedRuntime` and
 *   `semanticArgs`, when set, are that argv split: the bundled runtime
 *   location, then the arguments that select a saved context. Absent, the
 *   tail of `agentArgv` is the arguments.
 * @param {string} o.model the agent's model
 * @param {string|null} [o.path] a directory to put first on the gateway's `PATH`
 * @param {{ command: string, args: string[] }} [o.mcpServer] how the gateway starts `mcptest`
 * @param {object[]} [o.mcpServers] the stored servers the gateway starts with,
 *   as `agents.mcpServers` holds them; by default `mcptest` alone, started as
 *   `o.mcpServer` says. `[]` starts it with none (the desktop's Settings check,
 *   `verification/desktop/scripts/mcp-servers-gateway.mjs`, adds its own).
 * @param {boolean} [o.signedOut] start the gateway with no sign-in to hand an
 *   agent (`signedOutEnvironment`), for an agent that needs none
 * @param {object} [o.limits] the config's `limits`, as `docs/limits.md` names
 *   them (`{ agentIdleSeconds: 3 }`); the gateway's defaults when absent
 * @param {number} [o.reviewWaitSeconds] `agents.reviewWaitSeconds`: how long a
 *   review other than a read inside the workspace waits before it is denied;
 *   the gateway's default (five minutes) when absent
 * @param {object} [o.native] the config's `native` section
 *   (`{ enabled: false, listenAddress: "127.0.0.1:0" }`); absent is none
 * @param {string} [o.evidence] task-owned output directory. Before private data
 *   cleanup, preserve gateway.log and gateway-status.json here, never credentials
 *   or audit record contents. A failed evidence write still removes private data.
 * @param {Record<string, string>} [o.environment] more of the gateway's
 *   environment, such as `NESSA_GITHUB_APP`
 * @param {string[]} [o.serverArgs] more arguments after `nessa server`, on
 *   every launch, such as `["--web", dir]`
 * @returns the gateway: `{ directory, token, url, log, server, stop, restart }`.
 *   `token` is the owner token file's path; `log()` the gateway's output so
 *   far; `restart(signal, second)` kills it (a crash by default) and starts
 *   it again on the same directory and port. A function `second` runs once
 *   the old one has exited and before the new one starts. An object is
 *   assigned onto the environment for that launch and the ones after it,
 *   unless it has `overlay` or `whileStopped`: then `overlay` is that
 *   assignment and `whileStopped` is the function that runs in between;
 *   `server` the process running now; `stop(beforeRemove?)`
 *   stops it, waits for it and for the rest of its output (up to 2 s more), and
 *   calls an optional async `beforeRemove({ stopped, exitCode, signal })` while
 *   its final files remain readable, removes its directory, and says whether
 *   it exited. On a failed start, the
 *   error carries the gateway's output as `gatewayLog`.
 */
export async function startLocalGateway(o) {
  const stage = o.stage ?? "ci"
  if (!["ci", "dev"].includes(stage))
    throw new Error("verification gateways use ci or dev")
  const nessa = gatewayExecutable(o.executable)
  if (!existsSync(nessa))
    throw new Error(
      "build the gateway first (cargo build -p nessa-server), or set MCP_LIVE_NESSA",
    )
  const directory = realpathSync(
    mkdtempSync(join(tmpdir(), `nessa-mcp-live-${o.agent}-`)),
  )
  const output = []
  const log = () => output.join("")
  const logTail = () => {
    const text = log()
    return (o.sanitizeEvidence ? o.sanitizeEvidence(text) : text).slice(-4000)
  }
  let server = null
  // Its output streams closed: everything it wrote has been read.
  let closed = null
  let flushOutput = () => {}
  const stop = async (beforeRemove = async () => {}) => {
    let stopped = true
    // Stop the gateway, and wait for it, before its directory is removed: it
    // stops the agent and the MCP server it started, and its last words go
    // in the log.
    if (server) {
      server.kill("SIGTERM")
      if (!(await exited(server, STOP_GRACE_MS))) {
        server.kill("SIGKILL")
        stopped = await exited(server, STOP_KILL_WAIT_MS)
      }
      // Its exit can arrive before the last of its output is read. A child
      // that kept the streams open does not hold the stop up for long.
      if (stopped) await Promise.race([closed, sleep(2_000, undefined, { ref: false })])
      flushOutput()
    }
    const status = {
      stopped,
      exitCode: server?.exitCode ?? null,
      signal: server?.signalCode ?? null,
    }
    let failure
    for (const inspect of [
      () => o.inspectFinalEvidence?.({ directory, log }),
      () => beforeRemove(status),
    ]) {
      try {
        await inspect()
      } catch (error) {
        failure = failure
          ? new AggregateError([failure, error], "Final gateway inspections failed")
          : error
      }
    }
    try {
      if (o.evidence) {
        mkdirSync(o.evidence, { recursive: true })
        const text = log()
        writeFileSync(
          join(o.evidence, "gateway.log"),
          o.sanitizeEvidence ? o.sanitizeEvidence(text) : text,
        )
        writeFileSync(
          join(o.evidence, "gateway-status.json"),
          `${JSON.stringify(status, null, 2)}\n`,
        )
      }
    } catch (error) {
      failure = failure
        ? new AggregateError(
            [failure, error],
            "Final inspection and evidence retention failed",
          )
        : error
    } finally {
      rmSync(directory, { recursive: true, force: true })
    }
    if (failure) throw failure
    return stopped
  }
  try {
    const workspace = join(directory, "workspace")
    const env = gatewayEnvironment(o, directory, stage)
    const token = provisionOwner(nessa, env, directory)
    const configPath = join(directory, stage, "instances", o.instance, "config.json")
    writeFileSync(
      configPath,
      JSON.stringify({
        ...(o.stopChildrenOnParentStop === undefined
          ? {}
          : { subagents: { stopChildrenOnParentStop: o.stopChildrenOnParentStop } }),
        agents: {
          catalog: join(repoRoot, "crates/nessa-sdk/data/models.json"),
          workspace,
          selected: o.agent,
          mcpServers: o.mcpServers ?? [{ name: SERVER, ...o.mcpServer }],
          runtimes: {
            [o.agent]: {
              command: o.agentArgv[0],
              stagedRuntime: o.stagedRuntime ?? [],
              args: o.semanticArgs ?? o.agentArgv.slice(1),
              model: o.model,
              toolsEnabled: true,
            },
            // Other agents the gateway may carry a conversation on under.
            ...o.runtimes,
          },
          ...(o.reviewWaitSeconds ? { reviewWaitSeconds: o.reviewWaitSeconds } : {}),
        },
        ...(o.limits ? { limits: o.limits } : {}),
        ...(o.native ? { native: o.native } : {}),
        ...(o.webhooks ? { webhooks: o.webhooks } : {}),
        ...(o.telemetry ? { telemetry: o.telemetry } : {}),
      }),
    )
    chmodSync(configPath, 0o600)
    if (o.beforeListen) {
      await o.beforeListen({
        directory,
        stage,
        instance: o.instance,
        env,
        executable: nessa,
      })
    }
    const launch = async () => {
      server = spawn(nessa, ["server", ...(o.serverArgs ?? [])], {
        env,
        stdio: ["ignore", "pipe", "pipe"],
      })
      const running = server
      closed = new Promise((done) => running.once("close", done))
      const flushStreams = []
      flushOutput = () => flushStreams.forEach((flush) => flush())
      for (const stream of [running.stdout, running.stderr]) {
        let pending = ""
        stream.setEncoding("utf8")
        stream.on("data", (chunk) => {
          pending += chunk
          const end = pending.lastIndexOf("\n") + 1
          if (end === 0) return
          output.push(pending.slice(0, end))
          pending = pending.slice(end)
        })
        const flush = () => {
          if (pending) output.push(`${pending}\n`)
          pending = ""
        }
        stream.on("end", flush)
        flushStreams.push(flush)
      }
      for (let i = 0; ; i += 1) {
        // A gateway that already exited is not the one answering on the port.
        if (running.exitCode !== null)
          throw new Error(`gateway exited (${running.exitCode}):\n${logTail()}`)
        try {
          if ((await fetch(`http://127.0.0.1:${o.port}/health`)).ok) break
        } catch {}
        if (i > 240) throw new Error(`gateway never became healthy:\n${logTail()}`)
        await sleep(250)
      }
    }
    /**
     * Stops the gateway and starts it again on the same directory and port:
     * `SIGKILL` is a crash, `SIGTERM` its own shutdown. A function second
     * argument runs once the old one has exited and before the new one
     * starts, for a check that changes what the gateway will find on disk.
     * An object is assigned onto the environment for this launch and the
     * ones after it. An object with `overlay` or `whileStopped` does both:
     * `overlay` is that assignment, and `whileStopped` runs in between.
     * Resolves once the new one is healthy. Its output joins the same log.
     */
    const restart = async (signal = "SIGKILL", second) => {
      let whileStopped = async () => {}
      if (typeof second === "function") whileStopped = second
      else if (second && typeof second === "object") {
        if ("overlay" in second || "whileStopped" in second) {
          if (second.overlay) Object.assign(env, second.overlay)
          if (typeof second.whileStopped === "function")
            whileStopped = second.whileStopped
        } else Object.assign(env, second)
      }
      const previous = server
      previous.kill(signal)
      if (!(await exited(previous, STOP_GRACE_MS))) {
        previous.kill("SIGKILL")
        if (!(await exited(previous, STOP_KILL_WAIT_MS)))
          throw new Error(`the gateway (pid ${previous.pid}) did not exit`)
      }
      await Promise.race([closed, sleep(2_000, undefined, { ref: false })])
      flushOutput()
      await whileStopped()
      output.push(`\n--- restarted after ${signal} ---\n`)
      await launch()
    }
    await launch()
    return {
      directory,
      token,
      executable: nessa,
      environment: env,
      url: `http://127.0.0.1:${o.port}`,
      log,
      get server() {
        return server
      },
      stop,
      restart,
    }
  } catch (error) {
    let failure = error
    try {
      await stop()
    } catch (cleanup) {
      failure = new GatewayStartupCleanupError(
        [error, cleanup],
        "The gateway failed and its cleanup or diagnostic retention also failed",
      )
    }
    failure.gatewayLog = output.join("")
    throw failure
  }
}

export class GatewayStartupCleanupError extends AggregateError {}
