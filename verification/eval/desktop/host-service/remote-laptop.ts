import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { systemProcesses } from "../../src/process.ts"
import { waitFor } from "../../src/wait.ts"
import { fakeHosts, hostBundle, nessaHost, type FakeHosts } from "./fake-hosts.ts"

export type RemoteLaptop = {
  readonly scratch: string
  readonly nessa: string
  readonly fakes: FakeHosts
  readonly environment: Readonly<Record<string, string>>
  readonly tag: string
  readonly opened: string
  bundle(version: string, options?: { readonly broken?: boolean }): string
  host(...args: readonly string[]): ReturnType<typeof nessaHost>
  call(
    method: string,
    params?: Readonly<Record<string, unknown>>,
  ): Record<string, unknown>
  stop(): Promise<void>
}

function freePort(): Promise<number> {
  return new Promise((done) => {
    const server = createServer()
    server.listen(0, "127.0.0.1", () => {
      const address = server.address() as AddressInfo
      server.close(() => done(address.port))
    })
  })
}

export async function startRemoteLaptop(
  worldId: string,
  hosts: {
    readonly refusals: Readonly<Record<string, string | null>>
    readonly configured: readonly string[]
  },
  abort: AbortSignal,
): Promise<RemoteLaptop> {
  const processes = systemProcesses()
  const nessa = gatewayExecutable(undefined, process.env, repoRoot, "stress")
  if (!existsSync(nessa)) throw new Error(`no nessa binary at ${nessa}`)

  const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-remote-host-"))
  const laptop = join(scratch, "laptop")
  mkdirSync(laptop, { recursive: true, mode: 0o700 })
  const fakes = fakeHosts(scratch, hosts.refusals)
  const opened = join(scratch, "opened.txt")
  writeFileSync(
    join(fakes.bin, "browser"),
    `#!/bin/sh\nsed -n 's/.*url=\\([^"]*\\)".*/\\1/p' "$1" > ${opened}.part && mv ${opened}.part ${opened}\n`,
    { mode: 0o755 },
  )
  mkdirSync(join(laptop, ".ssh"), { recursive: true, mode: 0o700 })
  writeFileSync(
    join(laptop, ".ssh/config"),
    `Host ${hosts.configured.join(" ")}\n  User nessa\nHost *.corp\n`,
  )

  const port = await freePort()
  const passphrase = join(scratch, "passphrase")
  writeFileSync(passphrase, "remote-host-verification-passphrase\n", { mode: 0o600 })
  const environment: Record<string, string> = {
    PATH: `${fakes.bin}:${process.env.PATH ?? ""}`,
    HOME: laptop,
    NESSA_STAGE: "prod",
    NESSA_HOST: "127.0.0.1",
    NESSA_PORT: String(port),
    NESSA_DATA_DIR: join(laptop, "data"),
    ...fakes.laptop,
    NESSA_BROWSER_PROGRAM: join(fakes.bin, "browser"),
  }
  const tag = `eval-remote-host-${worldId}`

  const bundles = new Map<string, string>()
  const bundle = (version: string, options?: { readonly broken?: boolean }) => {
    const key = `${version}:${options?.broken === true}`
    const made = bundles.get(key) ?? hostBundle(scratch, nessa, version, options)
    bundles.set(key, made)
    return made
  }

  const gatewayProcess = processes.spawn({
    command: nessa,
    args: ["server", "--provision-local", "--vault-passphrase-file", passphrase],
    env: environment,
    tag,
  })
  const stop = async () => {
    if (gatewayProcess.exitStatus() === undefined) {
      processes.signalGroup(gatewayProcess.pid, "SIGTERM")
      await gatewayProcess.exited
    }
    fakes.stop()
    rmSync(scratch, { recursive: true, force: true })
  }

  try {
    await waitFor(
      () =>
        processes.run(
          "curl",
          ["-sf", `http://127.0.0.1:${port}/health`],
          environment,
          tag,
        ).status === 0,
      (up) => up,
      abort,
      "laptop gateway to answer /health",
    )
  } catch (error) {
    await stop()
    throw error
  }

  return {
    scratch,
    nessa,
    fakes,
    environment,
    tag,
    opened,
    bundle,
    host: (...args) => nessaHost(nessa, environment, ...args),
    call(method, params = {}) {
      const result = processes.run(
        nessa,
        ["call", method, "--params", JSON.stringify(params)],
        environment,
        tag,
      )
      try {
        return JSON.parse(result.stdout) as Record<string, unknown>
      } catch {
        return { stdout: result.stdout, stderr: result.stderr }
      }
    },
    stop,
  }
}
