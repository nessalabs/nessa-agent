import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { request, type IncomingHttpHeaders } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { freePort } from "../src/gateway-env.ts"
import { systemProcesses, waitFor } from "../src/index.ts"

export const NESSA_BINARY =
  process.env.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa")

export const hostOf = (deployment: string) => `${deployment}.cell.test`
export const originOf = (deployment: string) => `https://${hostOf(deployment)}`

export type CellResponse = {
  readonly status: number | undefined
  readonly headers: IncomingHttpHeaders
  readonly text: string
}

export type CellCommandResult = {
  readonly status: number | null
  readonly text: string
}

export type TenantCell = {
  readonly directory: string
  readonly data: Readonly<Record<string, string>>
  readonly port: number
  put(deployment: string, state: string, epoch: number): Promise<CellCommandResult>
  rows(): Promise<Record<string, Record<string, string>>>
  send(
    deployment: string,
    path: string,
    options?: {
      readonly method?: string
      readonly headers?: Record<string, string>
      readonly body?: string
      readonly host?: string
    },
  ): Promise<CellResponse>
  login(deployment: string, tokenOf: string): Promise<CellResponse>
  close(): Promise<void>
  shutdown(ms: number): Promise<{ readonly stopped: boolean; readonly left: number[] }>
  gateways(): Promise<number[]>
  log(): string
}

function cleanEnv(directory: string): Record<string, string> {
  return {
    PATH: process.env.PATH ?? "",
    HOME: join(directory, "home"),
  }
}

export async function startTenantCell(options: {
  readonly deployments: readonly string[]
  readonly abort: AbortSignal
}): Promise<TenantCell> {
  if (!existsSync(NESSA_BINARY)) {
    throw new Error("build the gateway first (cargo build -p nessa-server)")
  }
  const processes = systemProcesses()
  const directory = realpathSync(mkdtempSync(join(tmpdir(), "nessa-tenant-cell-")))
  const settings = join(directory, "deployments")
  const store = join(directory, "store")
  const tokens: Record<string, string> = {}
  const data: Record<string, string> = {}
  let port = 0
  let environment: Record<string, string> = {}
  try {
    chmodSync(directory, 0o700)
    for (const made of [settings, store, join(directory, "home")]) {
      mkdirSync(made, { mode: 0o700 })
    }
    port = await freePort()
    environment = {
      ...cleanEnv(directory),
      NESSA_CELL_ID: "stress",
      NESSA_CELL_TENANCY_FILE: join(store, "tenancy.sqlite"),
      NESSA_CELL_LISTEN: `127.0.0.1:${port}`,
      NESSA_CELL_DEPLOYMENTS: settings,
      NESSA_CELL_SOCKETS: join(directory, "s"),
      NESSA_CELL_GATEWAY: NESSA_BINARY,
    }
    for (const deployment of options.deployments) {
      data[deployment] = join(directory, deployment)
      mkdirSync(data[deployment], { mode: 0o700 })
      const own: Record<string, string> = {
        NESSA_STAGE: "ci",
        NESSA_DATA_DIR: data[deployment],
        NESSA_INSTANCE: deployment,
      }
      const token = join(directory, `${deployment}.token`)
      const init = await processes.runUntil(
        {
          command: NESSA_BINARY,
          args: ["auth", "init", "--local", "--owner-token-file", token],
          env: { ...cleanEnv(directory), ...own },
          tag: "eval-tenant-cell-init",
        },
        AbortSignal.any([options.abort, AbortSignal.timeout(30_000)]),
      )
      if (init.status !== 0) {
        throw new Error(`provisioning ${deployment} failed: ${init.stderr}`)
      }
      tokens[deployment] = token
      const lines = Object.entries({ ...own, NESSA_PUBLIC_ORIGIN: originOf(deployment) })
      writeFileSync(
        join(settings, `${deployment}.env`),
        lines.map(([name, value]) => `${name}=${value}\n`).join(""),
        { mode: 0o600 },
      )
    }
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    throw error
  }

  const tenancy = async (...words: string[]): Promise<CellCommandResult> => {
    const ran = await processes.runUntil(
      {
        command: NESSA_BINARY,
        args: ["cell", "tenancy", ...words],
        env: environment,
        tag: "eval-tenant-cell-tenancy",
      },
      AbortSignal.any([options.abort, AbortSignal.timeout(30_000)]),
    )
    return { status: ran.status, text: `${ran.stdout}${ran.stderr}` }
  }

  const rows = async (): Promise<Record<string, Record<string, string>>> => {
    const listed = await tenancy("list")
    return Object.fromEntries(
      listed.text
        .split("\n")
        .filter((line) => / organization=/.test(line))
        .map((line) => {
          const [deployment, ...fields] = line.split(" ")
          return [
            deployment ?? "",
            Object.fromEntries(
              fields.map((field) => {
                const eq = field.indexOf("=")
                return eq >= 0 ? [field.slice(0, eq), field.slice(eq + 1)] : [field, ""]
              }),
            ),
          ]
        }),
    )
  }

  const put = async (
    deployment: string,
    state: string,
    epoch: number,
  ): Promise<CellCommandResult> => {
    const stored = (await rows())[deployment]
    return tenancy(
      "put",
      deployment,
      "--organization",
      `org_${deployment}`,
      "--state",
      state,
      "--placement-epoch",
      String(epoch),
      ...(stored?.revision ? ["--expected-revision", stored.revision] : []),
    )
  }

  const server = processes.spawn({
    command: NESSA_BINARY,
    args: ["cell", "serve"],
    env: environment,
    tag: "eval-tenant-cell",
  })

  const waitExit = async (ms: number): Promise<boolean> => {
    if (server.exitStatus() !== undefined) return true
    let timer: ReturnType<typeof setTimeout> | undefined
    const done = await Promise.race([
      server.exited.then(() => true),
      new Promise<boolean>((resolve) => {
        timer = setTimeout(() => resolve(false), ms)
      }),
    ])
    if (timer !== undefined) clearTimeout(timer)
    return done
  }

  const send: TenantCell["send"] = (
    deployment,
    path,
    { method = "GET", headers = {}, body, host } = {},
  ) =>
    new Promise<CellResponse>((resolve, reject) => {
      const asked = request(
        {
          host: "127.0.0.1",
          port,
          path,
          method,
          agent: false,
          signal: options.abort,
          headers: {
            host: host ?? hostOf(deployment),
            connection: "close",
            ...headers,
          },
          timeout: 180_000,
        },
        (answer) => {
          let text = ""
          answer.setEncoding("utf8")
          answer.on("data", (chunk: string) => {
            text += chunk
          })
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

  const login = (deployment: string, tokenOf: string): Promise<CellResponse> => {
    const tokenPath = tokens[tokenOf]
    if (!tokenPath) {
      throw new Error(`unknown deployment token ${tokenOf}`)
    }
    return send(deployment, "/browser/login", {
      method: "POST",
      headers: {
        origin: originOf(deployment),
        "content-type": "application/json",
        "x-nessa-browser": "1",
      },
      body: JSON.stringify({
        token: readFileSync(tokenPath, "utf8").trim(),
      }),
    })
  }

  const close = async () => {
    try {
      if (server.exitStatus() === undefined && server.pid > 0) {
        processes.signalGroup(server.pid, "SIGTERM")
        if (!(await waitExit(60_000)) && server.exitStatus() === undefined) {
          processes.signalGroup(server.pid, "SIGKILL")
          await waitExit(5_000)
        }
      }
    } finally {
      rmSync(directory, { recursive: true, force: true })
    }
  }

  try {
    await waitFor(
      async () => {
        if (server.exitStatus() !== undefined) {
          throw new Error(
            `the cell exited (${server.exitStatus()?.code ?? server.exitStatus()?.signal})`,
          )
        }
        return send("none", "/health", { host: "127.0.0.1" }).then(
          (answer) => answer.status === 200,
          () => false,
        )
      },
      (ready) => ready,
      AbortSignal.any([options.abort, AbortSignal.timeout(30_000)]),
      "tenant cell to answer /health",
    )
  } catch (error) {
    const tail = server.output().slice(-2000)
    await close()
    throw new Error(
      `${error instanceof Error ? error.message : String(error)}:\n${tail}`,
      {
        cause: error,
      },
    )
  }

  const seen = new Set<number>()
  const gateways = async (): Promise<number[]> => {
    const listed = await processes.runUntil(
      {
        command: "pgrep",
        args: ["-P", String(server.pid)],
        env: { PATH: process.env.PATH ?? "" },
        tag: "eval-tenant-cell-pgrep",
      },
      AbortSignal.any([options.abort, AbortSignal.timeout(10_000)]),
    )
    const now = listed.stdout
      .split("\n")
      .filter(Boolean)
      .map((line) => Number(line))
      .filter((pid) => Number.isFinite(pid))
    for (const pid of now) seen.add(pid)
    return now
  }

  const shutdown = async (ms: number) => {
    await gateways()
    if (server.exitStatus() === undefined && server.pid > 0) {
      processes.signalGroup(server.pid, "SIGTERM")
    }
    const stopped = await waitExit(ms)
    const alive = new Set(processes.groupMembers(server.pid))
    return { stopped, left: [...seen].filter((pid) => alive.has(pid)) }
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
    log: () => server.output().slice(-4000),
  }
}
