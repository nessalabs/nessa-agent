import { spawn, spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { connect } from "node:net"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { CannotRun } from "../lib/cli.mjs"
import { freePort, repoRoot } from "../lib/server.mjs"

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

export default {
  name: "egressProxy",
  needs: ["modelProvider"],
  async start(context) {
    const executable = egressExecutable(context)
    if (!egressBuilt(executable))
      throw new CannotRun(
        `egressProxy: ${executable} has no \`egress serve\` subcommand yet (P2-5a)`,
      )
    const provider = context.fixtures.modelProvider
    const port = await freePort()
    const url = `http://127.0.0.1:${port}`
    const environment = {
      ...process.env,
      ...context.environment,
      NESSA_EGRESS_LISTEN: `127.0.0.1:${port}`,
      NESSA_EGRESS_ANTHROPIC_URL: provider.url,
      NESSA_EGRESS_OPENAI_URL: `${provider.url}/v1`,
      NESSA_EGRESS_PRICE_BOOK: provider.prices,
      ...(context.postgres ? { NESSA_LEDGER_DATABASE_URL: context.postgres } : {}),
    }
    const lines = []
    let child = null
    const launch = async () => {
      child = spawn(executable, ["egress", "serve"], {
        env: environment,
        stdio: ["ignore", "pipe", "pipe"],
      })
      for (const stream of [child.stdout, child.stderr])
        stream.on("data", (chunk) =>
          lines.push(...String(chunk).split("\n").filter(Boolean)),
        )
      if (!(await listening(port, child, 30_000)))
        throw new Error(
          `egressProxy did not listen on ${port}:\n${lines.slice(-40).join("\n")}`,
        )
    }
    const stop = async () => {
      if (!child || child.exitCode !== null || child.signalCode !== null) return
      const exited = new Promise((resolve) => child.once("exit", resolve))
      child.kill("SIGCONT")
      child.kill("SIGKILL")
      await exited
    }
    context.defer(stop)
    await launch()
    return {
      url,
      environment: { NESSA_MODEL_EGRESS_URL: url },
      pid: () => child.pid,
      log: () => lines.join("\n"),
      kill: stop,
      pause: () => child.kill("SIGSTOP"),
      resume: () => child.kill("SIGCONT"),
      async restart() {
        await stop()
        await launch()
      },
    }
  },
}
