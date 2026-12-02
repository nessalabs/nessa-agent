import { spawn } from "node:child_process"
import { readFileSync } from "node:fs"
import { request } from "node:http"
import { join } from "node:path"
import { exited } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { freePort } from "../lib/server.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "namespaceLocks",
  default: 1,
  what: "times a second gateway is started on the running gateway's namespace and refused namespace_in_use, while listen.json and the unix socket keep naming the running one, before the conversation goes on",
  after: 310,
}

function namespaceOf(environment) {
  const root = environment.NESSA_DATA_DIR
  const stage = environment.NESSA_STAGE
  const parts = stage === "prod" ? [root] : [root, stage]
  if (environment.NESSA_INSTANCE) parts.push("instances", environment.NESSA_INSTANCE)
  return join(...parts)
}

function listenRecord(environment) {
  return JSON.parse(
    readFileSync(join(namespaceOf(environment), "run", "listen.json"), "utf8"),
  )
}

function healthOverSocket(socketPath) {
  return new Promise((resolve) => {
    const asked = request(
      { socketPath, path: "/health", headers: { host: "127.0.0.1" }, timeout: 5_000 },
      (response) => {
        response.resume()
        resolve({
          status: response.statusCode,
          pid: Number(response.headers["x-nessa-endpoint-process-id"]),
        })
      },
    )
    asked.on("error", (error) => resolve({ error: error.message }))
    asked.on("timeout", () => asked.destroy(new Error("timed out")))
    asked.end()
  })
}

export default async function namespaceLockStep(run, step, failures) {
  const gateway = run.stack.gateway
  const environment = gateway.environment()
  const pid = gateway.server.pid
  const port = new URL(gateway.url).port
  const before = listenRecord(environment)
  if (before.pid !== pid) failures.push(`listen.json names pid ${before.pid}, not ${pid}`)
  if (before.tcp !== `127.0.0.1:${port}`)
    failures.push(`listen.json names ${before.tcp}, not 127.0.0.1:${port}`)
  if (!before.socket?.startsWith(environment.NESSA_SOCKET_DIR))
    failures.push(`listen.json names socket ${before.socket}`)
  const health = await healthOverSocket(before.socket)
  if (health.status !== 200 || health.pid !== pid)
    failures.push(`the unix socket answered health ${JSON.stringify(health)}`)
  const second = spawn(gateway.executable, ["server"], {
    env: { ...environment, NESSA_PORT: String(await freePort()) },
    stdio: ["ignore", "ignore", "pipe"],
  })
  let said = ""
  second.stderr.setEncoding("utf8")
  second.stderr.on("data", (chunk) => {
    said += chunk
  })
  if (!(await exited(second, 30_000))) {
    second.kill("SIGKILL")
    failures.push("a second gateway on the held namespace kept running")
  } else if (second.exitCode !== 29 || !said.includes("namespace_in_use"))
    failures.push(
      `the second gateway exited ${second.exitCode} without namespace_in_use: ${said.slice(-400)}`,
    )
  const after = listenRecord(environment)
  if (after.pid !== pid || after.socket !== before.socket)
    failures.push(
      `listen.json changed under the running gateway: ${JSON.stringify(after)}`,
    )
  const still = await healthOverSocket(before.socket)
  if (still.status !== 200 || still.pid !== pid)
    failures.push(`after the refusal the unix socket answered ${JSON.stringify(still)}`)
  await replyStep(run, step, failures)
}
