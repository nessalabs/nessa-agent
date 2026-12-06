import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { spawnSync } from "node:child_process"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { startLocalGateway } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { CannotRun, log } from "./cli.mjs"
import { connectClient, scriptedLaunch, waitFor } from "./gateway-stack.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { composerControls, css, keys } from "./selectors.mjs"
import {
  openStressConversation,
  selectStressModel,
  selectedStressConversation,
} from "./stress-conversation.mjs"
import { dock, prompt, shows } from "./stress-shared.mjs"
import { freePort, repoRoot } from "./server.mjs"

export const SANDBOX_AGENT = "claude"
const NOBODY = 65534

export const quote = (word) => `'${String(word).replaceAll("'", "'\\''")}'`

function runnerBinary(name) {
  const runner =
    process.env.NESSA_SANDBOX_RUNNER ??
    join(repoRoot, "target/debug/nessa-sandbox-runner")
  if (!existsSync(runner))
    throw new CannotRun(`${name}: no runner; cargo build -p nessa-sandbox-runner`)
  return runner
}

function wrappers(scratch, runner, argv, before) {
  const agent = join(scratch, "claude-agent-acp")
  writeFileSync(agent, `#!/bin/sh\nexec ${argv.map(quote).join(" ")}\n`)
  chmodSync(agent, 0o755)
  const wrapper = join(scratch, "runner")
  const root = process.getuid?.() === 0
  const enter = root
    ? [
        'if [ -z "$NESSA_STRESS_ENTERED" ]; then',
        '  NESSA_STRESS_ENTERED=1 exec unshare -m --propagation private "$0" "$@"',
        "fi",
        "unset NESSA_STRESS_ENTERED",
      ]
    : []
  const drop = root
    ? [
        'shown="$(dirname "$root")"',
        `chown -R ${NOBODY}:${NOBODY} "$shown"`,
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
        `  held="$(mktemp -d ${quote(join(scratch, "held.XXXXXX"))})"`,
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
        `exec setpriv --reuid=${NOBODY} --regid=${NOBODY} --clear-groups -- ${quote(runner)} "$@"`,
      ].join("\n")
    : `exec ${quote(runner)} "$@"`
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
      '  mkdir -p "$root/opt/nessa/agents/claude"',
      `  cp ${quote(agent)} "$root/opt/nessa/agents/claude/claude-agent-acp"`,
      "fi",
      ...(before ? [before] : []),
      drop,
      "",
    ].join("\n"),
  )
  chmodSync(wrapper, 0o755)
  return wrapper
}

/**
 * The sandbox measures a gateway logged, oldest first: each
 * `{ measure, provider, phase, value }`, with `phase` null when it has none.
 */
export function sandboxMeasures(logText) {
  return logText
    .split("\n")
    .filter((line) => line.includes("sandbox measure"))
    .map((line) => {
      const field = (name) =>
        new RegExp(`\\b${name}=(?:"([^"]*)"|(\\S+))`).exec(line)?.slice(1).find(Boolean)
      return {
        measure: field("measure") ?? null,
        provider: field("provider") ?? null,
        phase: field("phase") ?? null,
        value: Number(field("value")),
      }
    })
}

/**
 * A local address that hands each new connection to the replica that leads
 * when it arrives: what a runner dials to follow the leader of a pair.
 */
export function leaderFront(replicas) {
  const open = new Set()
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
  return new Promise((resolve) =>
    server.listen(0, "127.0.0.1", () =>
      resolve({
        url: `ws://127.0.0.1:${server.address().port}/v1/sandbox-runner`,
        close: () =>
          new Promise((done) => {
            server.close(done)
            for (const socket of open) socket.destroy()
          }),
      }),
    ),
  )
}

/** The runner pids the local-process provider recorded under `directory`. */
export function recordedRunners(directory) {
  if (!existsSync(directory)) return []
  return readdirSync(directory, { recursive: true })
    .map(String)
    .filter((path) => path.endsWith("runner.pid"))
    .map((path) => {
      try {
        return Number(readFileSync(join(directory, path), "utf8").split(" ")[0])
      } catch (error) {
        if (error.code === "ENOENT") return 0
        throw error
      }
    })
    .filter((pid) => Number.isInteger(pid) && pid > 0)
}

/** The pids of the processes whose working directory is inside `folder`. */
function cwdOf(pid) {
  try {
    return readlinkSync(join("/proc", pid, "cwd"))
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "ESRCH") return null
    if (error.code !== "EACCES" && error.code !== "EPERM") throw error
  }
  let uid
  try {
    uid = /^Uid:\s+(\d+)/m.exec(readFileSync(join("/proc", pid, "status"), "utf8"))?.[1]
  } catch {
    return null
  }
  const sandboxUid = process.getuid() === 0 ? NOBODY : process.getuid()
  if (Number(uid) !== sandboxUid) return null
  const seen = spawnSync(
    "setpriv",
    [
      `--reuid=${uid}`,
      `--regid=${uid}`,
      "--clear-groups",
      "readlink",
      `/proc/${pid}/cwd`,
    ],
    { encoding: "utf8" },
  )
  if (seen.status === 0) return seen.stdout.trim()
  if (!existsSync(join("/proc", pid))) return null
  throw new Error(
    `cannot tell where process ${pid} (uid ${uid}) runs: ${seen.stderr?.trim() || seen.error?.message}`,
  )
}

export function runnerWrapper(scratch, name, scenario, before) {
  chmodSync(scratch, 0o755)
  const launch = scriptedLaunch(SANDBOX_AGENT, { scenario })
  const copied = join(scratch, "scenario.json")
  if (existsSync(scenario)) {
    copyFileSync(scenario, copied)
    chmodSync(copied, 0o644)
  }
  return {
    launch,
    wrapper: wrappers(
      scratch,
      runnerBinary(name),
      launch.command.argv.map((word) => (word === scenario ? copied : word)),
      before,
    ),
  }
}

export function processesUnder(folder) {
  const found = []
  for (const entry of readdirSync("/proc")) {
    if (!/^\d+$/.test(entry)) continue
    const cwd = cwdOf(entry)
    if (cwd && (cwd === folder || cwd.startsWith(`${folder}/`))) found.push(Number(entry))
  }
  return found
}

export function alive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch {
    return false
  }
}

/**
 * A gateway whose chats run in org sandboxes on the local-process provider,
 * with the real runner started through a wrapper that installs the scripted
 * agent. `before` is shell run in that wrapper ahead of the runner, with
 * `$root` set to the instance's root; `environment` adds gateway variables,
 * or is a function of `{ scratch, wrapper }` that answers them.
 */
export async function startSandboxGateway(run, { name, instance, before, environment }) {
  const scratch = mkdtempSync(join(tmpdir(), `nessa-${instance}-`))
  const { launch, wrapper } = runnerWrapper(scratch, name, run.stack.scenario, before)
  let gateway
  try {
    gateway = await startLocalGateway({
      stage: "ci",
      agent: SANDBOX_AGENT,
      port: await freePort(),
      instance,
      agentArgv: launch.command.argv,
      stagedRuntime: launch.command.stagedRuntime,
      semanticArgs: launch.command.semanticArgs,
      model: launch.command.model,
      mcpServers: [],
      environment: {
        NESSA_SANDBOX_PROVIDER: "local-process",
        NESSA_SANDBOX_RUNNER: wrapper,
        ...(typeof environment === "function"
          ? await environment({ scratch, wrapper })
          : environment),
      },
    })
  } catch (error) {
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }
  const sandboxes = join(gateway.directory, "ci", "instances", instance, "sandboxes")
  let client
  let other
  try {
    client = await connectClient(gateway, instance, "panel")
    other = await run.windowOn(gateway)
  } catch (error) {
    client?.close()
    await gateway.stop().catch(() => {})
    rmSync(scratch, { recursive: true, force: true })
    throw error
  }
  const page = other.page
  const shown = new Set()
  const type = async (conversationId, text) => {
    if (!shown.has(conversationId)) {
      await openStressConversation(page, conversationId, undefined)
      shown.add(conversationId)
    }
    const box = dock(page).locator("textarea")
    await box.fill(text)
    await dock(page)
      .getByRole(...composerControls.send)
      .click({ timeout: 15_000 })
    return Boolean(await waitFor(async () => (await box.inputValue()) === "", 10_000))
  }
  const startChat = async (text) => {
    await page.keyboard.press(keys.newSession)
    const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    const model = catalog.models.find((row) => row.modelId === run.stack.profile.model)
    await selectStressModel(page, home.locator(css.modelChip), model.displayName)
    await home.locator(css.field).fill(text)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(page, text),
      30_000,
    )
    if (!conversationId) return null
    shown.add(conversationId)
    const created = await waitFor(
      () =>
        client.conversation.read(conversationId).then(
          () => true,
          () => false,
        ),
      30_000,
    )
    return created ? conversationId : null
  }
  const answered = async (conversationId, text, extra, say, seconds) => {
    const turn = await turnOf(conversationId, text, seconds * 1000)
    if (turn?.status !== "completed")
      say(`the turn "${extra}" ended ${turn?.status ?? "never"}, not completed`)
    else if (!JSON.stringify(turn).includes(`${SAYS.echo}${text}`))
      say(`the turn "${extra}" did not carry the agent's echo`)
    else if (!(await shows(page, `${SAYS.echo}${text}`)))
      say(`the window never showed the agent's answer to "${extra}"`)
  }
  async function turnOf(conversationId, text, ms) {
    let turn
    await waitFor(async () => {
      const view = await client.conversation.read(conversationId)
      turn = view.messages.find((each) => each.userText === text)
      return turn && turnEnded(turn.status)
    }, ms)
    return turn
  }
  const pidFiles = () =>
    existsSync(sandboxes)
      ? readdirSync(sandboxes, { recursive: true })
          .map(String)
          .filter((path) => path.endsWith("runner.pid"))
      : []
  const runnerPids = () =>
    pidFiles()
      .map((path) => Number(readFileSync(join(sandboxes, path), "utf8").split(" ")[0]))
      .filter((pid) => Number.isInteger(pid) && pid > 0)
  const instanceFolders = (generation) => {
    const instances = join(sandboxes, "instances")
    return existsSync(instances)
      ? readdirSync(instances)
          .filter((entry) => entry.endsWith(`-g${generation}`))
          .map((entry) => join(instances, entry))
      : []
  }
  return {
    gateway,
    get client() {
      return client
    },
    async restart(signal) {
      const old = client
      await gateway.restart(signal)
      old.close()
      client = await connectClient(gateway, instance, "panel")
    },
    async stop(conversationId) {
      if (!shown.has(conversationId)) {
        await openStressConversation(page, conversationId, undefined)
        shown.add(conversationId)
      }
      await dock(page)
        .getByRole(...composerControls.stop)
        .click({ timeout: 15_000 })
    },
    agentProcesses(generation) {
      const runners = new Set(runnerPids())
      return instanceFolders(generation)
        .flatMap(processesUnder)
        .filter((pid) => !runners.has(pid))
    },
    page,
    type,
    startChat,
    answered,
    sandboxes,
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
    scratch,
    pidFiles,
    runnerPids,
    liveRunners: () => runnerPids().filter(alive),
    measures: () => sandboxMeasures(gateway.log()),
    async sandbox(conversationId, wanted, ms = 30_000) {
      let last
      await waitFor(async () => {
        last = (await client.conversation.read(conversationId)).sandbox
        return wanted(last)
      }, ms)
      return last
    },
    async begin(step, extra, { say, seconds = 120 } = {}) {
      const text = prompt(run, STRESS.reply, step, extra)
      const conversationId = await startChat(text)
      if (!conversationId) {
        say(`the chat started in the window with "${extra}" was never listed`)
        return null
      }
      await answered(conversationId, text, extra, say, seconds)
      return conversationId
    },
    async turn(conversationId, step, extra, { say, seconds = 120 } = {}) {
      const text = prompt(run, STRESS.reply, step, extra)
      if (!(await type(conversationId, text)))
        say(`the window's composer kept the message "${extra}" after Send`)
      await answered(conversationId, text, extra, say, seconds)
      return client.conversation.read(conversationId)
    },
    async close() {
      client.close()
      await other.close().catch(() => {})
      const pids = runnerPids()
      try {
        if (run.evidence)
          writeFileSync(join(run.evidence, `${instance}.gateway.log`), gateway.log())
      } finally {
        await gateway.stop().catch(() => {})
        const left = [
          ...new Set([...pids, ...processesUnder(join(sandboxes, "instances"))]),
        ].filter(alive)
        for (const pid of left) {
          try {
            process.kill(pid, "SIGKILL")
          } catch {
            continue
          }
        }
        if (left.length)
          log(`${name}: killed processes the gateway left running: ${left.join(", ")}`)
        rmSync(scratch, { recursive: true, force: true })
      }
    },
  }
}
