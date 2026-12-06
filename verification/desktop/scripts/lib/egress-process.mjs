import { spawn, spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { connect } from "node:net"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { CannotRun } from "./cli.mjs"
import { repoRoot } from "./server.mjs"

export function egressExecutable(context = {}) {
  return (
    context.executable ??
    process.env.MCP_LIVE_NESSA ??
    join(repoRoot, "target/debug/nessa")
  )
}

export function egressBuilt(executable) {
  if (!existsSync(executable)) return false
  const probe = spawnSync(executable, ["egress", "serve", "--help"], {
    encoding: "utf8",
    timeout: 20_000,
  })
  return probe.status === 0
}

async function listening(port, child, ms) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    if (child.exitCode !== null || child.signalCode !== null) return false
    const open = await new Promise((resolve) => {
      const socket = connect({ host: "127.0.0.1", port }, () => {
        socket.end()
        resolve(true)
      })
      socket.on("error", () => resolve(false))
    })
    if (open) return true
    await sleep(100)
  }
  return false
}

/**
 * `nessa egress serve` on `port`, reading the namespace `environment` names,
 * forwarding to the fake `provider`; with `workloadPort`, it also takes
 * sandboxes over mTLS there.
 */
export async function startEgress({
  executable,
  environment,
  port,
  workloadPort,
  provider,
}) {
  if (!egressBuilt(executable))
    throw new CannotRun(`${executable} has no \`egress serve\` subcommand`)
  const env = {
    ...process.env,
    ...environment,
    NESSA_EGRESS_LISTEN: `127.0.0.1:${port}`,
    ...(workloadPort
      ? { NESSA_EGRESS_WORKLOAD_LISTEN: `127.0.0.1:${workloadPort}` }
      : {}),
    NESSA_EGRESS_ANTHROPIC_URL: provider.url,
    NESSA_EGRESS_OPENAI_URL: `${provider.url}/v1`,
    NESSA_EGRESS_PRICE_BOOK: provider.prices,
  }
  const lines = []
  let child = null
  const launch = async () => {
    child = spawn(executable, ["egress", "serve"], {
      env,
      stdio: ["ignore", "pipe", "pipe"],
    })
    for (const stream of [child.stdout, child.stderr])
      stream.on("data", (chunk) =>
        lines.push(...String(chunk).split("\n").filter(Boolean)),
      )
    for (const each of [port, workloadPort].filter(Boolean))
      if (!(await listening(each, child, 30_000)))
        throw new Error(
          `the egress did not listen on ${each}:\n${lines.slice(-40).join("\n")}`,
        )
  }
  const stop = async () => {
    if (!child || child.exitCode !== null || child.signalCode !== null) return
    const exited = new Promise((resolve) => child.once("exit", resolve))
    child.kill("SIGCONT")
    child.kill("SIGKILL")
    await exited
  }
  try {
    await launch()
  } catch (error) {
    await stop()
    throw error
  }
  return {
    url: `http://127.0.0.1:${port}`,
    pid: () => child.pid,
    log: () => lines.join("\n"),
    stop,
    pause: () => child.kill("SIGSTOP"),
    resume: () => child.kill("SIGCONT"),
    async restart() {
      await stop()
      await launch()
    },
  }
}
