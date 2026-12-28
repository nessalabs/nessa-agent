#!/usr/bin/env node
import { execFileSync, spawnSync } from "node:child_process"
import described from "../protocol/defaults/agents-described.json" with { type: "json" }
import {
  chmodSync,
  closeSync,
  constants,
  existsSync,
  fstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  renameSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from "node:fs"
import { randomUUID } from "node:crypto"
import { homedir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")

const MINIMUM_NODE_MAJOR = 20

const HARNESSES = "crates/nessa-sdk/harnesses"

export const AGENTS = Object.fromEntries(
  described.items
    .filter((agent) => agent.bundledEntry && agent.bundledModel)
    .map((agent) => [
      agent.name,
      {
        harness: `${HARNESSES}/${agent.bundledEntry.split("/")[0]}`,
        entry: `${HARNESSES}/${agent.bundledEntry}`,
        model: agent.bundledModel,
      },
    ]),
)

export const installHarness = (name) =>
  `(cd ${AGENTS[name].harness} && npm ci --omit=dev)`

function say(message) {
  process.stdout.write(`${message}\n`)
}

class UnusableConfiguration extends Error {}

function stop(reason, remedy) {
  say(`→ dev agent configuration is unusable: ${reason}`)
  const lines = Array.isArray(remedy) ? remedy : [remedy]
  for (const line of lines.filter(Boolean)) say(`  ${line}`)
  throw new UnusableConfiguration(reason)
}

class StoodDown extends Error {}

function skip(reason, remedy) {
  say(`→ dev agent not configured: ${reason}`)
  const lines = Array.isArray(remedy) ? remedy : [remedy]
  for (const line of lines.filter(Boolean)) say(`  ${line}`)
  say("  the gateway will start, but sending a message will report no agent")
  throw new StoodDown(reason)
}

export function namespaceRoot(env = process.env, home = homedir()) {
  const stage = env.NESSA_STAGE ?? "dev"
  const instance = env.NESSA_INSTANCE
  for (const segment of [stage, ...(instance === undefined ? [] : [instance])]) {
    if (!/^[A-Za-z0-9_-]+$/.test(segment))
      throw new Error(
        `stage and NESSA_INSTANCE must be nonempty alphanumeric, hyphen or underscore segments: ${segment}`,
      )
  }
  const dataDir = env.NESSA_DATA_DIR
  let base
  if (dataDir) {
    if (!dataDir.startsWith("/"))
      throw new Error("NESSA_DATA_DIR must be an absolute path")
    base = dataDir
  } else {
    if (!home || !home.startsWith("/")) throw new Error("HOME must be an absolute path")
    base = join(home, ".nessa")
  }
  const staged = stage === "prod" ? base : join(base, stage)
  return instance === undefined ? staged : join(staged, "instances", instance)
}

export function installedAgents(checkout, exists = existsSync) {
  return Object.keys(AGENTS).filter((name) => exists(join(checkout, AGENTS[name].entry)))
}

export function agentsBlock({ checkout, namespace, node, mcpBinary, agents }) {
  const workspace = join(namespace, "workspaces/default")
  const runtimes = {}
  for (const name of agents) {
    runtimes[name] = {
      command: node,
      args: [join(checkout, AGENTS[name].entry)],
      model: AGENTS[name].model,
      toolsEnabled: true,
      contextTokens: 200000,
      outputTokens: 64000,
    }
  }
  return {
    workspace,
    selected: agents[0],
    runtimes,
    ...(mcpBinary
      ? {
          mcpServers: [
            {
              name: "nessa",
              command: mcpBinary,
              args: [
                "--workspace",
                workspace,
                "--audit-directory",
                join(namespace, "process-audit"),
              ],
            },
          ],
        }
      : {}),
  }
}

function chooseNode() {
  const path = process.execPath
  const major = Number.parseInt(process.versions.node.split(".")[0], 10)
  if (!Number.isInteger(major) || major < MINIMUM_NODE_MAJOR)
    skip(
      `this script is running on Node ${process.versions.node}; the ACP harnesses need ${MINIMUM_NODE_MAJOR} or newer`,
      "install a supported Node and run the dev loop again",
    )
  if (!existsSync(path)) skip(`the running Node (${path}) is not a readable file`, "")
  return path
}

function findMcpBinary() {
  let targetDirectory = join(root, "target")
  try {
    targetDirectory = JSON.parse(
      execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
        cwd: root,
        encoding: "utf8",
      }),
    ).target_directory
  } catch {}
  for (const profile of ["debug", "release"]) {
    const candidate = join(targetDirectory, profile, "nessa-mcp")
    if (existsSync(candidate) && statSync(candidate).isFile()) return candidate
  }
  return undefined
}

function readExisting(path) {
  if (!existsSync(path)) return {}
  let text
  try {
    text = readFileSync(path, "utf8")
  } catch (error) {
    skip(
      `${path} could not be read (${error.message})`,
      "fix its permissions, then run again",
    )
  }
  let parsed
  try {
    parsed = JSON.parse(text)
  } catch (error) {
    skip(
      `${path} is not valid JSON (${error.message})`,
      "it was left untouched; repair it by hand — the gateway also refuses to start on it",
    )
  }
  if (parsed === null || typeof parsed !== "object" || Array.isArray(parsed))
    skip(`${path} is not a JSON object`, "it was left untouched; repair it by hand")
  return parsed
}

export function agentIsSettled(existing) {
  return existing.agents !== undefined
}

function checkExisting(existing, path, { held = false } = {}) {
  if (existing.agent !== undefined) {
    if (!held) {
      say(`→ ${path} still has the retired "agent" block beside "agents"`)
      say("  taking the lock to remove it")
      return false
    }
    retireAgentKey(existing, path)
  }
  if (existing.agents?.catalog !== undefined) {
    if (!held) {
      say(`→ ${path} still names "catalog" in "agents"`)
      say("  taking the lock to remove it")
      return false
    }
    retireCatalogKey(existing, path)
  }
  const agents = existing.agents
  if (agents === null) {
    say(`→ ${path} sets "agents": null, which is a gateway with no agents`)
    say('  it was left as it is; remove the "agents" line and rerun to have one written')
    return true
  }
  const runtimes = agents.runtimes ?? {}
  const missing = Object.values(runtimes)
    .flatMap((runtime) => [
      runtime?.command,
      ...(Array.isArray(runtime?.args) ? runtime.args : []),
    ])
    .filter(
      (value) => typeof value === "string" && value.startsWith("/") && !existsSync(value),
    )
  if (missing.length === 0) {
    const named = Object.keys(runtimes)
    say(
      `→ dev agents already configured in ${path} (${named.join(", ") || "none named"}); left as it is`,
    )
    return true
  }
  say(`→ dev agents in ${path} point at files that are not there:`)
  for (const value of missing) say(`    ${value}`)
  say('  it was left untouched. Reinstall what moved, or remove the "agents" block')
  say("  and run the dev loop again to have one written, after installing a harness:")
  for (const name of Object.keys(AGENTS)) say(`    ${installHarness(name)}`)
  return true
}

function checkUnderLock(configPath) {
  const lock = lockFor(configPath)
  if ("reason" in lock) {
    say(`→ not repairing ${configPath}: ${lock.reason}`)
    return
  }
  try {
    checkExisting(readExisting(configPath), configPath, { held: true })
  } finally {
    lock.release()
  }
}

function main() {
  if (process.platform === "win32")
    skip(
      "ACP agents need Unix process supervision, so a Windows checkout has none to configure",
      "",
    )
  let namespace
  try {
    namespace = namespaceRoot()
  } catch (error) {
    skip(error.message, "")
  }
  const configPath = join(namespace, "config.json")
  const existing = readExisting(configPath)
  if (agentIsSettled(existing)) {
    if (!checkExisting(existing, configPath)) checkUnderLock(configPath)
    return
  }

  const checkout = realpathSync(root)
  const agents = installedAgents(checkout)
  if (agents.length === 0)
    skip("no ACP harness is installed in this checkout", [
      ...Object.keys(AGENTS).map((name) => `run: ${installHarness(name)}`),
      "then start the dev loop again",
    ])
  const node = chooseNode()
  const mcpBinary = findMcpBinary()

  mkdirSync(join(namespace, "workspaces/default"), { recursive: true, mode: 0o700 })
  const block = agentsBlock({ checkout, namespace, node, mcpBinary, agents })

  publish({ configPath, agents: block, node, mcpBinary })
}

function lockFor(configPath) {
  const lock = `${configPath}.lock`
  let fd
  try {
    fd = openSync(
      lock,
      constants.O_CREAT |
        constants.O_WRONLY |
        constants.O_NONBLOCK |
        constants.O_NOFOLLOW,
      0o600,
    )
  } catch (error) {
    return { reason: `could not lock ${lock}: ${error.message}` }
  }
  try {
    if (!fstatSync(fd).isFile()) {
      closeQuiet(fd)
      return { reason: `${lock} must be a regular file` }
    }
  } catch (error) {
    closeQuiet(fd)
    return { reason: `could not lock ${lock}: ${error.message}` }
  }
  const childFd = fd === 3 ? 4 : 3
  const stdio = ["ignore", "ignore", "pipe"]
  while (stdio.length <= childFd) stdio.push("ignore")
  stdio[childFd] = fd
  const taken = spawnSync("perl", ["-e", flockProgram(childFd)], {
    stdio,
    encoding: "utf8",
    timeout: 5_000,
  })
  if (taken.status === 1) {
    closeQuiet(fd)
    return {
      reason: "its lock is held by another writer (the gateway, or another dev loop)",
    }
  }
  if (taken.error || taken.status !== 0) {
    closeQuiet(fd)
    const detail =
      taken.error?.message ?? (taken.stderr?.trim() || `perl exited ${taken.status}`)
    return { reason: `could not lock ${lock}: ${detail}` }
  }
  return { release: () => closeQuiet(fd) }
}

function flockProgram(childFd) {
  return `
use Fcntl qw(:flock);
open(my $fh, ">&=${childFd}") or die "fdopen: $!";
flock($fh, LOCK_EX|LOCK_NB) or do {
  if ($!{EWOULDBLOCK} || $!{EAGAIN}) { exit 1 }
  die "flock: $!";
};
exit 0;
`
}

function closeQuiet(fd) {
  try {
    closeSync(fd)
  } catch {}
}

function writeConfig(configPath, text) {
  const temporary = `${configPath}.${randomUUID()}.tmp`
  try {
    writeFileSync(temporary, text, { mode: 0o600, flag: "wx" })
    chmodSync(temporary, 0o600)
    renameSync(temporary, configPath)
  } catch (error) {
    try {
      unlinkSync(temporary)
    } catch {}
    throw error
  }
}

function retireAgentKey(existing, path) {
  const { agent: _retired, ...rest } = existing
  try {
    writeConfig(path, `${JSON.stringify(rest, null, 2)}\n`)
  } catch (error) {
    stop(`${path} still has the retired "agent" block and could not be repaired`, [
      error.message,
      "the gateway refuses to start on it: `agent` is an unknown field now",
      'delete the "agent" key by hand and run the dev loop again',
    ])
  }
  say(`→ ${path} carried the retired "agent" block beside "agents"`)
  say("    retired    the block an earlier version of this script wrote")
  say("               the gateway refuses to start while it is there")
}

function retireCatalogKey(existing, path) {
  const { catalog: _retired, ...agents } = existing.agents
  const { agent: _agent, ...rest } = existing
  try {
    writeConfig(path, `${JSON.stringify({ ...rest, agents }, null, 2)}\n`)
  } catch (error) {
    stop(`${path} still names "catalog" in "agents" and could not be repaired`, [
      error.message,
      "the gateway refuses to start on it: its catalog is compiled in now",
      'delete the "catalog" key from "agents" by hand and run the dev loop again',
    ])
  }
  existing.agents = agents
  say(`→ ${path} named "catalog" in "agents"`)
  say("    retired    the model catalog path an earlier version of this script wrote")
  say("               the gateway refuses to start while it is there")
}

export function publish({ configPath, agents, node, mcpBinary, interrupt }) {
  const lock = lockFor(configPath)
  if ("reason" in lock) {
    say(`→ not configuring ${configPath}: ${lock.reason}`)
    return false
  }
  try {
    return underLock({ configPath, agents, node, mcpBinary, interrupt })
  } finally {
    lock.release()
  }
}

function underLock({ configPath, agents, node, mcpBinary, interrupt }) {
  interrupt?.()
  const existing = readExisting(configPath)
  if (agentIsSettled(existing)) {
    checkExisting(existing, configPath, { held: true })
    return false
  }

  const { agent: retired, ...rest } = existing
  const merged = { ...rest, agents }
  const text = `${JSON.stringify(merged, null, 2)}\n`
  const round = JSON.parse(text)
  if (round.agent !== undefined)
    stop(
      "the generated configuration still holds the retired agent block",
      "please report this",
    )
  const survived = Object.entries(agents.runtimes).every(
    ([name, runtime]) =>
      round.agents.runtimes[name]?.command === node &&
      round.agents.runtimes[name]?.args?.[0] === runtime.args[0],
  )
  if (!survived || round.agents.selected !== agents.selected)
    stop("the generated configuration did not survive a round trip", "please report this")

  try {
    writeConfig(configPath, text)
  } catch (error) {
    skip(
      `could not write ${configPath} (${error.message})`,
      "check the namespace's permissions",
    )
  }

  say(`→ dev agents configured in ${configPath}`)
  if (retired !== undefined)
    say('    retired    the "agent" block an earlier version of this script wrote')
  say(`    node       ${node}`)
  for (const [name, runtime] of Object.entries(agents.runtimes))
    say(`    ${name.padEnd(10)} ${runtime.args[0]}`)
  say(`    selected   ${agents.selected}`)
  say(`    workspace  ${agents.workspace}`)
  say(
    mcpBinary
      ? `    nessa MCP  ${mcpBinary}`
      : '    nessa MCP  not built; omitted (cargo build -p nessa-mcp, then delete the "agents" block and rerun)',
  )
  return true
}

const invoked = process.argv[1] ? realpathSync(process.argv[1]) : ""
if (invoked === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    main()
  } catch (error) {
    if (error instanceof StoodDown) process.exit(0)
    if (!(error instanceof UnusableConfiguration)) throw error
    process.exit(1)
  }
}
