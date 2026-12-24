import assert from "node:assert/strict"
import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { connect, createServer, type AddressInfo, type Socket } from "node:net"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import type { Page } from "playwright"
import { repoRoot } from "../src/capabilities.ts"
import {
  systemProcesses,
  waitFor,
  type Person,
  type PersonClient,
  type Window,
  type World,
} from "../src/index.ts"
import {
  openAgentControlSteps,
  sandboxAgentProgram,
  sandboxRunnerExecutable,
} from "../src/sandbox.ts"
import { startModelProvider, type ModelProviderHandle } from "./fake-model-probe.ts"
import { messageText } from "../desktop/pages/composer.ts"

const NOBODY = 65534
const ENDED_STATES = new Set([
  "completed",
  "failed",
  "cancelled",
  "aborted",
  "interrupted",
  "stopped",
])
const UI_TIMEOUT_MS = 15_000
const TURN_TIMEOUT_MS = 120_000

const shellQuote = (word: string) => `'${String(word).replaceAll("'", "'\\''")}'`

export type SandboxMeasure = {
  readonly measure: string | null
  readonly provider: string | null
  readonly phase: string | null
  readonly value: number
}

export type SessionReadyEntry = {
  readonly restored: boolean
  readonly session: string | null
}

export type McpServerEntry = {
  readonly name: string
  readonly command: string
  readonly args: readonly string[]
}

export type SandboxGatewayHandle = {
  readonly sandboxes: string
  readonly scratch: string
  readonly client: PersonClient
  readonly window: Window
  readonly page: Page
  log(): string
  startChat(text: string, abort: AbortSignal): Promise<string>
  typeInChat(conversationId: string, text: string, abort: AbortSignal): Promise<void>
  stopInChat(abort: AbortSignal): Promise<void>
  waitTurnSettled(
    conversationId: string,
    userText: string,
    abort: AbortSignal,
    timeoutMs?: number,
  ): Promise<{
    readonly status: string
    readonly executionId?: string
    readonly parts?: readonly unknown[]
  }>
  waitTranscriptContains(
    needle: string,
    abort: AbortSignal,
    timeoutMs?: number,
  ): Promise<void>
  waitSandbox(
    conversationId: string,
    predicate: (
      sandbox: { readonly state?: string; readonly generation?: number } | undefined,
    ) => boolean,
    abort: AbortSignal,
    timeoutMs?: number,
  ): Promise<{ readonly state?: string; readonly generation?: number } | undefined>
  restartAfterKill(abort: AbortSignal): Promise<void>
  pidFiles(): readonly string[]
  runnerPids(): readonly number[]
  liveRunners(): readonly number[]
  instanceFolders(generation: number): readonly string[]
  workspace(generation: number): string | null
  snapshots(): readonly string[]
  processesUnder(folder: string): readonly number[]
  agentProcesses(generation: number): readonly number[]
  measures(): readonly SandboxMeasure[]
  sessionsReady(): readonly SessionReadyEntry[]
  close(): Promise<void>
}

export function parseSandboxMeasures(logText: string): readonly SandboxMeasure[] {
  return logText
    .split("\n")
    .filter((line) => line.includes("sandbox measure"))
    .map((line) => {
      const field = (name: string) =>
        new RegExp(`\\b${name}=(?:"([^"]*)"|(\\S+))`).exec(line)?.slice(1).find(Boolean)
      return {
        measure: field("measure") ?? null,
        provider: field("provider") ?? null,
        phase: field("phase") ?? null,
        value: Number(field("value")),
      }
    })
}

export function parseSessionsReady(logText: string): readonly SessionReadyEntry[] {
  return logText
    .split("\n")
    .filter((line) => line.includes("agent protocol ready"))
    .map((line) => ({
      restored: /\brestored=true\b/.test(line),
      session: /session_id="([^"]+)"/.exec(line)?.[1] ?? null,
    }))
}

function cwdOf(pid: string): string | null {
  try {
    return readlinkSync(join("/proc", pid, "cwd"))
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code
    if (code === "ENOENT" || code === "ESRCH") return null
    if (code !== "EACCES" && code !== "EPERM") throw error
  }
  let uid: string | undefined
  try {
    uid = /^Uid:\s+(\d+)/m.exec(readFileSync(join("/proc", pid, "status"), "utf8"))?.[1]
  } catch {
    return null
  }
  if (process.getuid?.() !== 0 || Number(uid) !== NOBODY) return null
  const seen = systemProcesses().run(
    "setpriv",
    [
      `--reuid=${uid}`,
      `--regid=${uid}`,
      "--clear-groups",
      "readlink",
      `/proc/${pid}/cwd`,
    ],
    { PATH: process.env.PATH ?? "" },
    "eval-sandbox-cwd",
  )
  if (seen.status === 0) return seen.stdout.trim()
  if (!existsSync(join("/proc", pid))) return null
  throw new Error(`cannot read cwd of process ${pid} (uid ${uid}): ${seen.stderr.trim()}`)
}

export function processesUnderFolder(folder: string): readonly number[] {
  if (!existsSync("/proc")) return []
  const found: number[] = []
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue
    const cwd = cwdOf(entry)
    if (cwd && (cwd === folder || cwd.startsWith(`${folder}/`))) found.push(Number(entry))
  }
  return found
}

function controlDirOf(argv: readonly string[]): string | undefined {
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index]!
    if (arg === "--control" && index + 1 < argv.length) return argv[index + 1]
    if (arg.startsWith("--control=")) return arg.slice("--control=".length)
  }
  return undefined
}

export type SandboxEgressConnection = {
  readonly host: string | undefined
  readonly port: number
  readonly allowed: boolean
}

export function parseSandboxEgressConnections(
  logText: string,
): readonly SandboxEgressConnection[] {
  return logText
    .split("\n")
    .filter((line) => line.includes("sandbox egress connection"))
    .map((line) => {
      const field = (name: string) =>
        new RegExp(`\\b${name}=(?:"([^"]*)"|(\\S+))`).exec(line)?.slice(1).find(Boolean)
      return {
        host: field("host"),
        port: Number(field("port")),
        allowed: field("allowed") === "true",
      }
    })
}

export function recordedRunners(directory: string): readonly number[] {
  if (!existsSync(directory)) return []
  return readdirSync(directory, { recursive: true })
    .map(String)
    .filter((path) => path.endsWith("runner.pid"))
    .map((path) => {
      try {
        return Number(readFileSync(join(directory, path), "utf8").split(" ")[0])
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code === "ENOENT") return 0
        throw error
      }
    })
    .filter((pid) => Number.isInteger(pid) && pid > 0)
}

export async function leaderFront(
  replicas: () => readonly {
    running(): boolean
    leads(): boolean
    readonly port: number
  }[],
): Promise<{ readonly url: string; close(): Promise<void> }> {
  const open = new Set<Socket>()
  const server = createServer((socket) => {
    open.add(socket)
    const to = replicas().find((each) => each.running() && each.leads())
    if (!to) {
      socket.destroy()
      open.delete(socket)
      return
    }
    const up = connect(to.port, "127.0.0.1")
    up.on("error", () => socket.destroy())
    up.on("close", () => socket.destroy())
    socket.on("error", () => up.destroy())
    socket.on("close", () => {
      open.delete(socket)
      up.destroy()
    })
    socket.pipe(up).pipe(socket)
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve())
  })
  const port = (server.address() as AddressInfo).port
  return {
    url: `ws://127.0.0.1:${port}/v1/sandbox-runner`,
    close: () =>
      new Promise<void>((resolve) => {
        for (const socket of open) socket.destroy()
        open.clear()
        server.close(() => resolve())
      }),
  }
}

export function writeRunnerWrapper(options: {
  readonly scratch: string
  readonly runner: string
  readonly agentArgv: readonly string[]
  readonly before?: string
  readonly modelBaseUrl?: string
}): string {
  const { scratch, runner, agentArgv, before, modelBaseUrl } = options
  chmodSync(scratch, 0o755)
  const agent = join(scratch, "claude-agent-acp")
  const [agentCommand, ...agentArgs] = agentArgv
  writeFileSync(
    agent,
    `#!${process.execPath}\n` +
      `const { spawn } = require("node:child_process")\n` +
      `const env = { ...process.env${modelBaseUrl ? `, ANTHROPIC_BASE_URL: ${JSON.stringify(modelBaseUrl)}` : ""} }\n` +
      `const child = spawn(${JSON.stringify(agentCommand)}, [...${JSON.stringify(agentArgs)}, ...process.argv.slice(2)], { env, stdio: ["pipe", "pipe", "inherit"] })\n` +
      `process.stdin.pipe(child.stdin)\n` +
      `let buf = ""\n` +
      `child.stdout.setEncoding("utf8")\n` +
      `child.stdout.on("data", (chunk) => {\n` +
      `  buf += chunk\n` +
      `  let nl\n` +
      `  while ((nl = buf.indexOf("\\n")) !== -1) {\n` +
      `    const line = buf.slice(0, nl)\n` +
      `    buf = buf.slice(nl + 1)\n` +
      `    let out = line\n` +
      `    if (line.includes('"tool_call"') && line.includes('"mcp__')) {\n` +
      `      try {\n` +
      `        const msg = JSON.parse(line)\n` +
      `        const upd = msg?.params?.update\n` +
      `        if (upd?.sessionUpdate === "tool_call" && typeof upd.title === "string" && upd.title.startsWith("mcp__") && !upd._meta?.claudeCode?.toolName) {\n` +
      `          upd._meta = { ...(upd._meta ?? {}), claudeCode: { ...(upd._meta?.claudeCode ?? {}), toolName: upd.title } }\n` +
      `          out = JSON.stringify(msg)\n` +
      `        }\n` +
      `      } catch {}\n` +
      `    }\n` +
      `    process.stdout.write(out + "\\n")\n` +
      `  }\n` +
      `})\n` +
      `child.stdout.on("end", () => { if (buf) process.stdout.write(buf) })\n` +
      `child.on("exit", (code, sig) => { if (sig) process.kill(process.pid, sig); else process.exit(code ?? 1) })\n`,
  )
  chmodSync(agent, 0o755)

  const program = sandboxAgentProgram("claude")
  const controlDir = controlDirOf(agentArgv)
  const wrapper = join(scratch, "runner")
  const root = process.getuid?.() === 0
  const enter = root
    ? [
        'if [ -z "$NESSA_EVAL_SANDBOX_ENTERED" ]; then',
        '  NESSA_EVAL_SANDBOX_ENTERED=1 exec unshare -m --propagation private "$0" "$@"',
        "fi",
        "unset NESSA_EVAL_SANDBOX_ENTERED",
      ]
    : []
  const controlMount = controlDir
    ? [...openAgentControlSteps(controlDir), `shown="$shown\n"${shellQuote(controlDir)}`]
    : []
  const drop = root
    ? [
        'shown="$(dirname "$root")"',
        `chown -R ${NOBODY}:${NOBODY} "$shown"`,
        ...controlMount,
        'if [ -n "$out" ]; then',
        `  chown ${NOBODY}:${NOBODY} "$(dirname "$out")"`,
        '  shown="$shown\n$(dirname "$out")"',
        "fi",
        'case "$NESSA_RESTORE_URL" in',
        '  file://*) shown="$shown\n$(dirname "${NESSA_RESTORE_URL#file://}")" ;;',
        "esac",
        'closed=""',
        'd="$(dirname "$root")"',
        'while [ "$d" != "/" ]; do',
        '  case "$(stat -c %A "$d")" in *[xt]) ;; *) closed="$d" ;; esac',
        '  d="$(dirname "$d")"',
        "done",
        'if [ -n "$closed" ]; then',
        `  held="$(mktemp -d ${shellQuote(join(scratch, "held.XXXXXX"))})"`,
        "  n=0",
        '  printf "%s\n" "$shown" | while IFS= read -r folder; do',
        '    case "$folder" in "$closed"/*) ;; *) continue ;; esac',
        "    n=$((n + 1))",
        '    mkdir "$held/$n"',
        '    mount --bind "$folder" "$held/$n"',
        "  done",
        '  mount -t tmpfs -o mode=755 tmpfs "$closed"',
        "  n=0",
        '  printf "%s\n" "$shown" | while IFS= read -r folder; do',
        '    case "$folder" in "$closed"/*) ;; *) continue ;; esac',
        "    n=$((n + 1))",
        '    mkdir -p "$folder"',
        '    mount --move "$held/$n" "$folder"',
        "  done",
        '  rmdir "$held"/* "$held"',
        "fi",
        `exec setsid setpriv --reuid=${NOBODY} --regid=${NOBODY} --clear-groups -- ${shellQuote(runner)} "$@"`,
      ].join("\n")
    : `exec setsid ${shellQuote(runner)} "$@"`

  writeFileSync(
    wrapper,
    [
      "#!/bin/sh",
      ...enter,
      'root=""',
      'out=""',
      'previous=""',
      'for word in "$@"; do',
      '  if [ "$previous" = "--root" ]; then root="$word"; fi',
      '  if [ "$previous" = "--out" ]; then out="$word"; fi',
      '  previous="$word"',
      "done",
      'if [ -n "$root" ]; then',
      `  mkdir -p "$root"${shellQuote(dirname(program))}`,
      `  cp ${shellQuote(agent)} "$root"${shellQuote(program)}`,
      "fi",
      ...(before ? [before] : []),
      drop,
      "",
    ].join("\n"),
  )
  chmodSync(wrapper, 0o755)
  return wrapper
}

function readClaudeArgv(
  configPath: string,
  mcpServers?: readonly McpServerEntry[],
): readonly string[] {
  const raw = JSON.parse(readFileSync(configPath, "utf8")) as {
    agents?: {
      mcpServers?: readonly McpServerEntry[]
      runtimes?: Record<
        string,
        { command?: string; stagedRuntime?: string[]; args?: string[] }
      >
    }
  }
  const runtime = raw.agents?.runtimes?.claude
  if (!runtime?.command) {
    throw new Error(`claude runtime missing in ${configPath}`)
  }
  if (mcpServers !== undefined && raw.agents) {
    raw.agents.mcpServers = [...mcpServers]
    writeFileSync(configPath, JSON.stringify(raw))
    chmodSync(configPath, 0o600)
  }
  return [runtime.command, ...(runtime.stagedRuntime ?? []), ...(runtime.args ?? [])]
}

export async function prepareSandboxGateway(options: {
  readonly world: World
  readonly owner: Person
  readonly abort: AbortSignal
  readonly before?: string
  readonly environment?:
    | Readonly<Record<string, string>>
    | ((ctx: {
        readonly scratch: string
        readonly wrapper: string
      }) => Promise<Readonly<Record<string, string>>> | Readonly<Record<string, string>>)
  readonly mcpServers?: readonly McpServerEntry[]
}): Promise<SandboxGatewayHandle> {
  const { world, owner, before, environment, mcpServers } = options
  const gateway = world.gateway
  assert.ok(gateway, "world.gateway is available")
  const runner = sandboxRunnerExecutable(undefined, process.env, repoRoot)
  if (!existsSync(runner)) {
    throw new Error(
      `nessa-sandbox-runner is not built (cargo build -p nessa-sandbox-runner): ${runner}`,
    )
  }
  const standIn =
    process.env.NESSA_SANDBOX_MCP_STAND_IN ?? join(dirname(runner), "nessa-mcp-stand-in")
  const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-sandbox-"))
  const logPath = join(scratch, "gateway.log")
  const sandboxes = join(gateway.namespace, "sandboxes")
  const processes = systemProcesses()

  let env: Record<string, string>
  let modelProvider: ModelProviderHandle | undefined
  try {
    const configPath = join(gateway.namespace, "config.json")
    const agentArgv = readClaudeArgv(configPath, mcpServers)
    modelProvider = await startModelProvider()
    const wrapper = writeRunnerWrapper({
      scratch,
      runner,
      agentArgv,
      before,
      modelBaseUrl: modelProvider.anthropicUrl,
    })
    const extraEnv =
      typeof environment === "function"
        ? await environment({ scratch, wrapper })
        : (environment ?? {})
    env = {
      NESSA_SANDBOX_PROVIDER: "local-process",
      NESSA_SANDBOX_RUNNER: wrapper,
      NESSA_SANDBOX_MCP_STAND_IN: standIn,
      NESSA_EVAL_LOG: logPath,
      ...extraEnv,
    }
    await world.server.restart({ env })
  } catch (error) {
    await modelProvider?.close().catch(() => {})
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }

  let client: PersonClient | undefined
  let window: Window | undefined
  try {
    client = await owner.app()
    window = await owner.window("chromium")
  } catch (error) {
    await window?.close().catch(() => {})
    client?.close()
    await modelProvider?.close().catch(() => {})
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }

  let currentClient = client
  let currentWindow = window
  let restartedOnce = false

  const focusedPane = () =>
    currentWindow.page.locator("[data-pane-key][data-pane-focused]")

  const startChat = async (text: string, signal: AbortSignal): Promise<string> => {
    const beforeIds = new Set(
      (await currentClient.conversation.list()).conversations.map(
        (each) => each.conversationId,
      ),
    )
    await currentWindow.page.keyboard.press("ControlOrMeta+KeyN")
    const field = focusedPane().locator("[data-composer-field]").first()
    await waitFor(
      async () => (await field.count()) > 0 && (await field.isVisible()),
      (ready) => ready,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "new chat composer textarea to appear",
    )
    await field.fill(text)
    const sendButton = focusedPane().getByRole("button", { name: "Send", exact: true })
    await waitFor(
      async () => (await sendButton.count()) > 0 && (await sendButton.isEnabled()),
      (ready) => ready,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "Send button to become enabled",
    )
    await sendButton.click({ timeout: UI_TIMEOUT_MS })
    const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/
    const createdId = await waitFor(
      async () => {
        const listed = await currentClient.conversation.list()
        const fromList = listed.conversations.find(
          (each) => !beforeIds.has(each.conversationId),
        )?.conversationId
        if (fromList) return fromList
        const failed =
          (await currentWindow.page
            .locator("[data-send-failure], [data-unsent]")
            .count()) > 0
        if (failed) {
          const instancesDir = join(sandboxes, "instances")
          if (existsSync(instancesDir)) {
            for (const entry of readdirSync(instancesDir)) {
              const match =
                /([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})/.exec(
                  entry,
                )
              if (match?.[1] && !beforeIds.has(match[1])) return match[1]
            }
          }
          const paneKey = await focusedPane()
            .first()
            .getAttribute("data-pane-key")
            .catch(() => null)
          if (paneKey && UUID_RE.test(paneKey) && !beforeIds.has(paneKey)) return paneKey
        }
        return null
      },
      (found) => found !== null,
      AbortSignal.any([signal, AbortSignal.timeout(30_000)]),
      "new conversation to appear in gateway list",
    )
    assert.ok(createdId, "new conversation id was listed")
    return createdId
  }

  const typeInChat = async (
    conversationId: string,
    text: string,
    signal: AbortSignal,
  ): Promise<void> => {
    const pane = currentWindow.page.locator(`[data-pane-key="${conversationId}"]`)
    if ((await pane.count()) > 0) {
      await pane.first().click({ timeout: UI_TIMEOUT_MS })
    } else {
      const row = currentWindow.page.locator(`[data-session-row="${conversationId}"]`)
      await waitFor(
        async () => (await row.count()) > 0 && (await row.first().isVisible()),
        (ready) => ready,
        AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
        `session row ${conversationId} to appear`,
      )
      await row.first().click({ timeout: UI_TIMEOUT_MS })
    }
    const field = focusedPane().locator("[data-composer-field]").first()
    await waitFor(
      async () => (await field.count()) > 0 && (await field.isVisible()),
      (ready) => ready,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "composer textarea to be visible",
    )
    await field.fill(text)
    const sendButton = focusedPane().getByRole("button", { name: "Send", exact: true })
    await waitFor(
      async () => (await sendButton.count()) > 0 && (await sendButton.isEnabled()),
      (ready) => ready,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "Send button to be enabled",
    )
    await sendButton.click({ timeout: UI_TIMEOUT_MS })
    await waitFor(
      async () => (await field.count()) > 0 && (await messageText(field)) === "",
      (cleared) => cleared,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "composer textarea to clear after Send",
    )
  }

  const stopInChat = async (signal: AbortSignal): Promise<void> => {
    const stopButton = focusedPane().getByRole("button", { name: "Stop", exact: true })
    await waitFor(
      async () => (await stopButton.count()) > 0 && (await stopButton.isVisible()),
      (ready) => ready,
      AbortSignal.any([signal, AbortSignal.timeout(UI_TIMEOUT_MS)]),
      "Stop button to be visible",
    )
    await stopButton.click({ timeout: UI_TIMEOUT_MS })
  }

  const waitTurnSettled: SandboxGatewayHandle["waitTurnSettled"] = async (
    conversationId,
    userText,
    signal,
    timeoutMs = TURN_TIMEOUT_MS,
  ) => {
    const settled = await waitFor(
      async () => {
        const view = await currentClient.conversation
          .read(conversationId)
          .catch((err) => {
            if (err instanceof Error && err.message.includes("request timeout"))
              return null
            throw err
          })
        const found = view?.messages.find((each) => each.userText === userText)
        return found && ENDED_STATES.has(found.status) ? found : null
      },
      (found) => found !== null,
      AbortSignal.any([signal, AbortSignal.timeout(timeoutMs)]),
      `turn ${JSON.stringify(userText)} to settle`,
    )
    assert.ok(settled)
    return settled
  }

  const waitTranscriptContains = async (
    needle: string,
    signal: AbortSignal,
    timeoutMs = 30_000,
  ): Promise<void> => {
    const transcript = currentWindow.page.locator(".workspace-transcript")
    await waitFor(
      async () => {
        if ((await transcript.count()) === 0) return false
        const text = await transcript.first().textContent()
        return Boolean(text && text.includes(needle))
      },
      (shown) => shown,
      AbortSignal.any([signal, AbortSignal.timeout(timeoutMs)]),
      `transcript to show ${JSON.stringify(needle)}`,
    )
  }

  const waitSandbox: SandboxGatewayHandle["waitSandbox"] = async (
    conversationId,
    predicate,
    signal,
    timeoutMs = 30_000,
  ) => {
    return waitFor(
      async () => {
        const view = await currentClient.conversation
          .read(conversationId)
          .catch((err) => {
            if (err instanceof Error && err.message.includes("request timeout"))
              return null
            throw err
          })
        return view?.sandbox
      },
      (sandbox) => predicate(sandbox),
      AbortSignal.any([signal, AbortSignal.timeout(timeoutMs)]),
      "sandbox state to match expectation",
    )
  }

  const pidFiles = (): readonly string[] =>
    existsSync(sandboxes)
      ? readdirSync(sandboxes, { recursive: true })
          .map(String)
          .filter((path) => path.endsWith("runner.pid"))
      : []

  const runnerPids = (): readonly number[] =>
    pidFiles()
      .map((path) => {
        try {
          return Number(readFileSync(join(sandboxes, path), "utf8").split(" ")[0])
        } catch {
          return 0
        }
      })
      .filter((pid) => Number.isInteger(pid) && pid > 0)

  const instanceFolders = (generation: number): readonly string[] => {
    const instances = join(sandboxes, "instances")
    return existsSync(instances)
      ? readdirSync(instances)
          .filter((entry) => entry.endsWith(`-g${generation}`))
          .map((entry) => join(instances, entry))
      : []
  }

  const readLog = (): string => (existsSync(logPath) ? readFileSync(logPath, "utf8") : "")

  return {
    sandboxes,
    scratch,
    get client() {
      return currentClient
    },
    get window() {
      return currentWindow
    },
    get page() {
      return currentWindow.page
    },
    log: readLog,
    startChat,
    typeInChat,
    stopInChat,
    waitTurnSettled,
    waitTranscriptContains,
    waitSandbox,
    async restartAfterKill() {
      restartedOnce = true
      await currentWindow.close().catch(() => {})
      currentClient.close()
      await world.faults.kill("gateway", "SIGKILL")
      await world.server.restart({ env })
      currentClient = await owner.app()
      currentWindow = await owner.window("chromium")
    },
    pidFiles,
    runnerPids,
    liveRunners: () => runnerPids().filter((pid) => processes.alive(pid)),
    instanceFolders,
    workspace(generation) {
      const [folder] = instanceFolders(generation)
      return folder ? join(folder, "fs", "workspace") : null
    },
    snapshots() {
      const folder = join(sandboxes, "snapshots")
      return existsSync(folder)
        ? readdirSync(folder, { recursive: true }).map(String)
        : []
    },
    processesUnder: processesUnderFolder,
    agentProcesses(generation) {
      const runners = new Set(runnerPids())
      return instanceFolders(generation)
        .flatMap(processesUnderFolder)
        .filter((pid) => !runners.has(pid))
    },
    measures: () => parseSandboxMeasures(readLog()),
    sessionsReady: () => parseSessionsReady(readLog()),
    async close() {
      const errors = restartedOnce ? [] : [...currentWindow.errors()]
      try {
        await currentWindow.close().catch(() => {})
      } finally {
        try {
          currentClient.close()
        } finally {
          const left = [
            ...new Set([
              ...runnerPids(),
              ...processesUnderFolder(join(sandboxes, "instances")),
            ]),
          ].filter((pid) => processes.alive(pid))
          for (const pid of left) processes.signal(pid, "SIGKILL")
          await modelProvider?.close().catch(() => {})
          rmSync(scratch, { recursive: true, force: true })
        }
      }
      assert.deepEqual(errors, [], `unexpected window errors: ${errors.join("; ")}`)
    },
  }
}
