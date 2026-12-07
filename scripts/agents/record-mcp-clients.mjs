// Record how each pinned agent's MCP client opens a connection, by running it.
//
// Nessa's MCP servers (the gateway's built-in ones, `nessa mcp`, nessa-mcp)
// are only reachable if every pinned agent accepts the protocol revision they
// answer `initialize` with. What a client asks for and accepts is not in any
// release note, so it is measured: the pinned archive (from
// crates/nessa-agent-install/data/agent-releases.json, digest checked) is
// unpacked, and its real MCP client is pointed at a probe server that answers
// `initialize` with one candidate revision at a time. A client accepted the
// answer if it went on to send `notifications/initialized`.
//
//   node scripts/agents/record-mcp-clients.mjs          # rewrite mcp-clients.json
//   node scripts/agents/record-mcp-clients.mjs --check  # fail if it is out of date
//
// Writes scripts/agents/mcp-clients.json. mcp-clients.test.mjs fails when a
// pin moves without this being run again, the Rust tests check every Nessa
// MCP server's answer against the recording, and the stress suite's scripted
// agent opens its MCP servers the way the recording says its agent does.
import { spawn, execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..")
export const RELEASES = join(root, "crates/nessa-agent-install/data/agent-releases.json")
export const RECORDING = join(root, "scripts/agents/mcp-clients.json")

/** Revisions offered as answers. The last is no revision at all: a client that accepts it accepts anything. */
export const CANDIDATES = [
  "2026-07-28",
  "2025-11-25",
  "2025-06-18",
  "2025-03-26",
  "2024-11-05",
  "2024-10-07",
]
const NONSENSE = "1900-01-01"

/** The pinned release each agent is recorded from: the Linux x86-64 glibc build. */
export function recordedRelease(releases, agent) {
  const entry = releases.agents[agent]?.find(
    (release) =>
      release.operatingSystem === "linux" &&
      release.architecture === "x86_64" &&
      release.libc === "gnu",
  )
  if (!entry) throw new Error(`agent-releases.json has no linux x86_64 gnu ${agent}`)
  return entry
}

const PROBE = `
import { createInterface } from "node:readline"
import { appendFileSync } from "node:fs"
createInterface({ input: process.stdin }).on("line", (line) => {
  let message
  try { message = JSON.parse(line) } catch { return }
  appendFileSync(process.env.PROBE_LOG, JSON.stringify(message) + "\\n")
  if (message.id === undefined || message.method === undefined) return
  const result =
    message.method === "initialize"
      ? { protocolVersion: process.env.PROBE_ANSWER, capabilities: { tools: {} }, serverInfo: { name: "probe", version: "1" } }
      : message.method === "tools/list"
        ? { tools: [] }
        : message.method.endsWith("/list") ? { [message.method.split("/")[0]]: [] } : {}
  process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: message.id, result }) + "\\n")
})
`

function run(command, args, options, input) {
  return new Promise((resolvePromise) => {
    const child = spawn(command, args, { ...options, stdio: ["pipe", "pipe", "pipe"] })
    let stdout = ""
    child.stdout.on("data", (chunk) => {
      stdout += chunk
      if (input?.done(stdout)) child.kill("SIGTERM")
    })
    child.stderr.resume()
    const timer = setTimeout(() => child.kill("SIGKILL"), 90_000)
    child.on("close", () => {
      clearTimeout(timer)
      resolvePromise(stdout)
    })
    if (input) for (const line of input.lines) child.stdin.write(`${line}\n`)
    else child.stdin.end()
  })
}

/** How each agent is made to open the probe: its own MCP health check. */
const OPENERS = {
  async claude(binary, home, server) {
    const env = { ...process.env, HOME: home, CLAUDE_CONFIG_DIR: join(home, ".claude") }
    execFileSync(
      binary,
      [
        "mcp",
        "add",
        "-s",
        "user",
        "probe",
        ...server.envArgs("-e"),
        "--",
        ...server.command,
      ],
      { env, stdio: "ignore" },
    )
    await run(binary, ["mcp", "list"], { env, cwd: home })
  },
  async opencode(binary, home, server) {
    const env = {
      ...process.env,
      HOME: home,
      XDG_CONFIG_HOME: join(home, ".config"),
      XDG_DATA_HOME: join(home, ".local/share"),
    }
    writeFileSync(
      join(home, "opencode.json"),
      JSON.stringify({
        mcp: {
          probe: { type: "local", command: server.command, environment: server.env },
        },
      }),
    )
    await run(binary, ["mcp", "list"], { env, cwd: home })
  },
  async kiro(binary, home, server) {
    await run(
      binary,
      ["acp", "--agent-engine", "v2"],
      {
        env: {
          ...process.env,
          HOME: home,
          KIRO_HOME: join(home, ".kiro"),
          KIRO_NO_AUTO_UPDATE: "1",
          KIRO_API_KEY: process.env.KIRO_API_KEY ?? "recorder",
        },
        cwd: home,
      },
      {
        lines: [
          JSON.stringify({
            jsonrpc: "2.0",
            id: 1,
            method: "initialize",
            params: { protocolVersion: 1, clientCapabilities: {} },
          }),
          JSON.stringify({
            jsonrpc: "2.0",
            id: 2,
            method: "session/new",
            params: {
              cwd: home,
              mcpServers: [
                {
                  name: "probe",
                  command: server.command[0],
                  args: server.command.slice(1),
                  env: Object.entries(server.env).map(([name, value]) => ({
                    name,
                    value,
                  })),
                },
              ],
            },
          }),
        ],
        done: (stdout) => stdout.split("\n").some((line) => /"id":2[,}]/.test(line)),
      },
    )
  },
  async antigravity(binary, home, server) {
    const settings = join(home, ".gemini", "antigravity-cli")
    mkdirSync(settings, { recursive: true })
    writeFileSync(
      join(settings, "settings.json"),
      JSON.stringify({ modelProvider: "gemini" }),
    )
    await run(
      binary,
      ["acp", "--disable-telemetry"],
      {
        env: {
          ...process.env,
          HOME: home,
          GEMINI_API_KEY: process.env.GEMINI_API_KEY ?? "recorder",
        },
        cwd: home,
      },
      {
        lines: [
          JSON.stringify({
            jsonrpc: "2.0",
            id: 1,
            method: "initialize",
            params: { protocolVersion: 1, clientCapabilities: {} },
          }),
          JSON.stringify({
            jsonrpc: "2.0",
            id: 2,
            method: "session/new",
            params: {
              cwd: home,
              mcpServers: [
                {
                  name: "probe",
                  command: server.command[0],
                  args: server.command.slice(1),
                  env: Object.entries(server.env).map(([name, value]) => ({
                    name,
                    value,
                  })),
                },
              ],
            },
          }),
        ],
        done: (stdout) => stdout.split("\n").some((line) => /"id":2[,}]/.test(line)),
      },
    )
  },
  async codex(binary, home, server) {
    const codexHome = join(home, ".codex")
    mkdirSync(codexHome, { recursive: true })
    const env = Object.entries(server.env)
      .map(([k, v]) => `${k} = ${JSON.stringify(v)}`)
      .join(", ")
    writeFileSync(
      join(codexHome, "config.toml"),
      `[mcp_servers.probe]\ncommand = ${JSON.stringify(server.command[0])}\nargs = ${JSON.stringify(server.command.slice(1))}\nenv = { ${env} }\n`,
    )
    await run(
      binary,
      ["app-server"],
      { env: { ...process.env, HOME: home, CODEX_HOME: codexHome }, cwd: home },
      {
        lines: [
          JSON.stringify({
            jsonrpc: "2.0",
            id: 1,
            method: "initialize",
            params: { clientInfo: { name: "recorder", version: "1" } },
          }),
          JSON.stringify({ jsonrpc: "2.0", method: "initialized" }),
          JSON.stringify({
            jsonrpc: "2.0",
            id: 2,
            method: "mcpServerStatus/list",
            params: {},
          }),
        ],
        done: (stdout) => stdout.split("\n").some((line) => line.startsWith('{"id":2')),
      },
    )
  },
}

/** What `binary` (agent `agent`) asks for, and whether it accepts `answer`. */
async function probe(agent, binary, work, answer) {
  const home = mkdtempSync(join(work, `${agent}-`))
  const log = join(home, "probe.jsonl")
  const script = join(work, "probe.mjs")
  writeFileSync(script, PROBE)
  const env = { PROBE_ANSWER: answer, PROBE_LOG: log }
  const server = {
    command: [process.execPath, script],
    env,
    envArgs: (flag) => Object.entries(env).flatMap(([k, v]) => [flag, `${k}=${v}`]),
  }
  await OPENERS[agent](binary, home, server)
  const messages = existsSync(log)
    ? readFileSync(log, "utf8")
        .trim()
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line))
    : []
  const initialize = messages.find((message) => message.method === "initialize")
  if (!initialize) throw new Error(`${agent} never sent initialize to the probe`)
  return {
    asks: initialize.params.protocolVersion,
    accepted: messages.some((message) => message.method === "notifications/initialized"),
  }
}

async function unpack(release, work, agent) {
  const response = await fetch(release.archiveUrl)
  if (!response.ok) throw new Error(`${release.archiveUrl}: ${response.status}`)
  const bytes = Buffer.from(await response.arrayBuffer())
  const digest = createHash("sha256").update(bytes).digest("hex")
  if (digest !== release.archiveDigest)
    throw new Error(`${agent}: archive digest ${digest} is not the pinned one`)
  const directory = join(work, `${agent}-package`)
  mkdirSync(directory)
  writeFileSync(join(directory, "archive.tgz"), bytes)
  execFileSync("tar", ["-xzf", "archive.tgz"], { cwd: directory })
  const launch = release.files.find((file) => file.role === "launch")
  if (!launch) throw new Error(`${agent}: no launch file in agent-releases.json`)
  return join(directory, launch.path)
}

export async function record() {
  const releases = JSON.parse(readFileSync(RELEASES, "utf8"))
  const work = mkdtempSync(join(tmpdir(), "nessa-mcp-clients-"))
  const only = process.env.NESSA_RECORD_AGENTS?.split(",").filter(Boolean)
  const agents = only ? { ...JSON.parse(readFileSync(RECORDING, "utf8")).agents } : {}
  try {
    for (const agent of Object.keys(OPENERS).sort()) {
      if (only && !only.includes(agent)) continue
      const release = recordedRelease(releases, agent)
      const binary = await unpack(release, work, agent)
      let asks
      const accepts = []
      for (const answer of [...CANDIDATES, NONSENSE]) {
        const seen = await probe(agent, binary, work, answer)
        if (asks !== undefined && seen.asks !== asks)
          throw new Error(`${agent} asked ${asks}, then ${seen.asks}`)
        asks = seen.asks
        if (seen.accepted) accepts.push(answer)
      }
      agents[agent] = {
        version: release.version,
        asks,
        accepts: accepts.includes(NONSENSE) ? "any" : accepts,
      }
      process.stderr.write(
        `${agent} ${release.version}: asks ${asks}, accepts ${JSON.stringify(agents[agent].accepts)}\n`,
      )
    }
  } finally {
    rmSync(work, { recursive: true, force: true })
  }
  return {
    comment:
      "Generated by scripts/agents/record-mcp-clients.mjs from the pinned agents in agent-releases.json; do not edit by hand.",
    agents: Object.fromEntries(
      Object.entries(agents).sort(([a], [b]) => a.localeCompare(b)),
    ),
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const recorded = `${JSON.stringify(await record(), null, 2)}\n`
  if (process.argv.includes("--check")) {
    const kept = JSON.stringify(JSON.parse(readFileSync(RECORDING, "utf8")), null, 2)
    if (`${kept}\n` !== recorded) {
      process.stderr.write(
        `mcp-clients.json is out of date; run node scripts/agents/record-mcp-clients.mjs\n${recorded}`,
      )
      process.exit(1)
    }
  } else {
    writeFileSync(RECORDING, recorded)
    execFileSync("npx", ["prettier", "--write", RECORDING], {
      cwd: root,
      stdio: "ignore",
    })
  }
}
