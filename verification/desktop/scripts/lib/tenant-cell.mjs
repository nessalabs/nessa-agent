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
import { request } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { setTimeout as sleep } from "node:timers/promises"
import { freePort, repoRoot } from "./server.mjs"

export const NESSA = process.env.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa")
export const hostOf = (deployment) => `${deployment}.cell.test`
export const originOf = (deployment) => `https://${hostOf(deployment)}`

export async function until(check, ms) {
  const end = Date.now() + ms
  do {
    if (await check()) return true
    await sleep(200)
  } while (Date.now() < end)
  return false
}

function exited(child, ms) {
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true)
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve(false), ms)
    child.once("exit", () => {
      clearTimeout(timer)
      resolve(true)
    })
  })
}

function clean(directory) {
  return { PATH: process.env.PATH, HOME: join(directory, "home") }
}

export function childrenOf(pid) {
  const listed = spawnSync("pgrep", ["-P", String(pid)], { encoding: "utf8" })
  return listed.stdout.split("\n").filter(Boolean).map(Number)
}

export async function startTenantCell({ deployments }) {
  if (!existsSync(NESSA))
    throw new Error("build the gateway first (cargo build -p nessa-server)")
  const directory = realpathSync(mkdtempSync(join(tmpdir(), "nessa-tenant-cell-")))
  chmodSync(directory, 0o700)
  const settings = join(directory, "deployments")
  const store = join(directory, "store")
  for (const made of [settings, store, join(directory, "home")])
    mkdirSync(made, { mode: 0o700 })
  const port = await freePort()
  const environment = {
    ...clean(directory),
    NESSA_CELL_ID: "stress",
    NESSA_CELL_TENANCY_FILE: join(store, "tenancy.sqlite"),
    NESSA_CELL_LISTEN: `127.0.0.1:${port}`,
    NESSA_CELL_DEPLOYMENTS: settings,
    NESSA_CELL_SOCKETS: join(directory, "s"),
    NESSA_CELL_GATEWAY: NESSA,
  }
  const tokens = {}
  const data = {}
  for (const deployment of deployments) {
    data[deployment] = join(directory, deployment)
    mkdirSync(data[deployment], { mode: 0o700 })
    const own = {
      NESSA_STAGE: "ci",
      NESSA_DATA_DIR: data[deployment],
      NESSA_INSTANCE: deployment,
    }
    const token = join(directory, `${deployment}.token`)
    const init = spawnSync(
      NESSA,
      ["auth", "init", "--local", "--owner-token-file", token],
      {
        env: { ...clean(directory), ...own },
        encoding: "utf8",
      },
    )
    if (init.status !== 0)
      throw new Error(`provisioning ${deployment} failed: ${init.stderr}`)
    tokens[deployment] = token
    const lines = Object.entries({ ...own, NESSA_PUBLIC_ORIGIN: originOf(deployment) })
    writeFileSync(
      join(settings, `${deployment}.env`),
      lines.map(([name, value]) => `${name}=${value}\n`).join(""),
      { mode: 0o600 },
    )
  }
  const output = []
  const tenancy = (...words) => {
    const ran = spawnSync(NESSA, ["cell", "tenancy", ...words], {
      env: environment,
      encoding: "utf8",
    })
    return { status: ran.status, text: `${ran.stdout}${ran.stderr}` }
  }
  const rows = () =>
    Object.fromEntries(
      tenancy("list")
        .text.split("\n")
        .filter((line) => / organization=/.test(line))
        .map((line) => {
          const [deployment, ...fields] = line.split(" ")
          return [deployment, Object.fromEntries(fields.map((field) => field.split("=")))]
        }),
    )
  const put = (deployment, state, epoch) => {
    const stored = rows()[deployment]
    return tenancy(
      "put",
      deployment,
      "--organization",
      `org_${deployment}`,
      "--state",
      state,
      "--placement-epoch",
      String(epoch),
      ...(stored ? ["--expected-revision", stored.revision] : []),
    )
  }
  const server = spawn(NESSA, ["cell", "serve"], {
    env: environment,
    stdio: ["ignore", "pipe", "pipe"],
  })
  for (const stream of [server.stdout, server.stderr]) {
    stream.setEncoding("utf8")
    stream.on("data", (chunk) => output.push(chunk))
  }
  const send = (deployment, path, { method = "GET", headers = {}, body, host } = {}) =>
    new Promise((resolve, reject) => {
      const asked = request(
        {
          host: "127.0.0.1",
          port,
          path,
          method,
          agent: false,
          headers: { host: host ?? hostOf(deployment), connection: "close", ...headers },
          timeout: 180_000,
        },
        (answer) => {
          let text = ""
          answer.setEncoding("utf8")
          answer.on("data", (chunk) => (text += chunk))
          answer.on("end", () =>
            resolve({ status: answer.statusCode, headers: answer.headers, text }),
          )
        },
      )
      asked.on("timeout", () =>
        asked.destroy(new Error(`${path} at ${deployment} did not answer`)),
      )
      asked.on("error", reject)
      asked.end(body)
    })
  const login = (deployment, tokenOf) =>
    send(deployment, "/browser/login", {
      method: "POST",
      headers: {
        origin: originOf(deployment),
        "content-type": "application/json",
        "x-nessa-browser": "1",
      },
      body: JSON.stringify({
        token: spawnSync("cat", [tokens[tokenOf]], { encoding: "utf8" }).stdout.trim(),
      }),
    })
  const close = async () => {
    server.kill("SIGTERM")
    if (!(await exited(server, 60_000))) {
      server.kill("SIGKILL")
      await exited(server, 5_000)
    }
    rmSync(directory, { recursive: true, force: true })
  }
  try {
    const listening = await until(async () => {
      if (server.exitCode !== null)
        throw new Error(`the cell exited (${server.exitCode})`)
      return send("none", "/health", { host: "127.0.0.1" }).then(
        (answer) => answer.status === 200,
        () => false,
      )
    }, 30_000)
    if (!listening) throw new Error("the cell never listened")
  } catch (error) {
    await close()
    throw new Error(`${error.message}:\n${output.join("").slice(-2000)}`, {
      cause: error,
    })
  }
  const seen = new Set()
  const gateways = () => {
    const now = childrenOf(server.pid)
    for (const pid of now) seen.add(pid)
    return now
  }
  const alive = (pid) => {
    try {
      process.kill(pid, 0)
      return true
    } catch {
      return false
    }
  }
  const shutdown = async (ms) => {
    gateways()
    server.kill("SIGTERM")
    const stopped = await exited(server, ms)
    return { stopped, left: [...seen].filter(alive) }
  }
  return {
    directory,
    data,
    port,
    put,
    rows,
    send,
    login,
    close,
    shutdown,
    gateways,
    log: () => output.join("").slice(-4000),
  }
}
