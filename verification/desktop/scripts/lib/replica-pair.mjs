/**
 * Two replicas of one shared deployment on one machine (ADR 1705), for the
 * two-replica check (`../two-replica.mjs`) and its steps.
 *
 * Both replicas run `nessa server` on the same data directory, each on its
 * own port, and share one Postgres database through
 * `NESSA_DEPLOYMENT_DATABASE_URL`: the deployment lease and the record store
 * live there. Exactly one leads at a time; the other waits for the lease and
 * does not listen. A replica whose term ends exits with status 75 and is
 * started again here as a new incarnation of its slot.
 */
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import {
  exited,
  SERVER,
  startLocalGateway,
} from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { connectClient, scriptedLaunch } from "./gateway-stack.mjs"
import { freePort } from "./server.mjs"

/** The exit status of a gateway whose term ended (`composition/leader.rs`). */
export const TERM_ENDED_EXIT = 75

/**
 * Starts slot `a` as the first leader, then slot `b` beside it, waiting.
 * `ttlMs` is the lease's time to live: a dead leader's successor takes over
 * within about that long.
 */
export async function startReplicaPair({
  postgres,
  agent = "claude",
  scenario,
  instance = "two-replica",
  ttlMs = 1500,
}) {
  if (!postgres) throw new Error("the two-replica check needs a Postgres URL")
  const deployment = `stress-${randomBytes(6).toString("hex")}`
  const shared = {
    NESSA_DEPLOYMENT_DATABASE_URL: postgres,
    NESSA_DEPLOYMENT_ID: deployment,
    NESSA_LEASE_TTL_MS: String(ttlMs),
  }
  const launch = scriptedLaunch(agent, { scenario })
  const first = await startLocalGateway({
    agent,
    port: await freePort(),
    instance,
    agentArgv: launch.command.argv,
    stagedRuntime: launch.command.stagedRuntime,
    semanticArgs: launch.command.semanticArgs,
    model: launch.command.model,
    path: launch.command.path,
    mcpServers: [{ name: SERVER, ...launch.mcp }],
    signedOut: launch.signedOut,
    environment: { ...shared, NESSA_REPLICA_SLOT: "a" },
  })
  const replicas = []
  const pair = {
    agent,
    instance,
    deployment,
    ttlMs,
    directory: first.directory,
    /** Every process started so far, oldest first. */
    replicas,
    /** Start another incarnation of `slot`, on a port of its own. */
    async start(slot) {
      const port = await freePort()
      const child = spawn(first.executable, ["server"], {
        env: { ...first.environment, NESSA_PORT: String(port), NESSA_REPLICA_SLOT: slot },
        stdio: ["ignore", "pipe", "pipe"],
      })
      const replica = wrap(slot, port, child)
      replicas.push(replica)
      return replica
    },
    /** The replica answering health, waiting up to `ms` for one to. */
    async leader(ms = 60_000) {
      const end = Date.now() + ms
      do {
        for (const replica of replicas)
          if (replica.running() && (await replica.healthy())) return replica
        await sleep(200)
      } while (Date.now() < end)
      throw new Error(
        `no replica leads after ${ms} ms:\n${replicas.map((each) => each.describe()).join("\n")}`,
      )
    },
    /** A client of `replica`, signed in as the owner. */
    connect(replica) {
      return connectClient({ url: replica.url, token: first.token }, instance)
    },
    /** What every replica said, for a failure report. */
    logs() {
      return replicas.map((each) => each.describe()).join("\n")
    },
    async close() {
      for (const replica of replicas.slice(1)) await replica.stop()
      await first.stop()
    },
  }
  // The first replica is the one startLocalGateway runs and stops.
  replicas.push(
    Object.assign(wrap("a", Number(new URL(first.url).port), first.server, first.log), {
      stop: async () => {},
    }),
  )
  return pair
}

function wrap(slot, port, child, existingLog) {
  const output = []
  if (!existingLog)
    for (const stream of [child.stdout, child.stderr]) {
      stream.setEncoding("utf8")
      stream.on("data", (chunk) => output.push(chunk))
    }
  const log = existingLog ?? (() => output.join(""))
  return {
    slot,
    port,
    child,
    url: `http://127.0.0.1:${port}`,
    log,
    running: () => child.exitCode === null && child.signalCode === null,
    async healthy() {
      try {
        const answer = await fetch(`http://127.0.0.1:${port}/health`, {
          signal: AbortSignal.timeout(1_000),
        })
        return answer.ok
      } catch {
        return false
      }
    },
    /** The epoch this replica said it leads at, or null. */
    epoch() {
      const found = [...log().matchAll(/leading the deployment.*?epoch[=:" ]+(\d+)/g)]
      return found.length ? Number(found.at(-1)[1]) : null
    },
    pause: () => child.kill("SIGSTOP"),
    resume: () => child.kill("SIGCONT"),
    kill: () => child.kill("SIGKILL"),
    exited: (ms) => exited(child, ms),
    async stop() {
      if (child.exitCode !== null || child.signalCode !== null) return
      child.kill("SIGCONT")
      child.kill("SIGTERM")
      if (!(await exited(child, 10_000))) child.kill("SIGKILL")
      await exited(child, 5_000)
    },
    describe() {
      return `--- replica ${slot} (pid ${child.pid}, exit ${child.exitCode ?? child.signalCode ?? "running"}) ---\n${log().slice(-3000)}`
    },
  }
}

/**
 * Reads `conversationId` on `client` until `check(view)` holds, up to `ms`;
 * the last view either way.
 */
export async function viewUntil(client, conversationId, check, ms) {
  const end = Date.now() + ms
  let view = null
  do {
    view = await client.conversation.read(conversationId).catch(() => view)
    if (view && check(view)) return view
    await sleep(250)
  } while (Date.now() < end)
  return view
}
