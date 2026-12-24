import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { connect } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import type { ChildProcessHandle, PersonClient } from "../src/api.ts"
import {
  freePort,
  gatewayEnvironment,
  provisionOwner,
  STOP_GRACE_MS,
} from "../src/gateway-env.ts"
import { waitHealthy } from "../src/gateway-health.ts"
import { loadClient } from "../src/person.ts"
import { systemProcesses } from "../src/process.ts"
import {
  startHostedOidc,
  type HostedIdentityProvider,
  type HostedOidcOptions,
} from "../src/hosted-oidc.ts"
import { waitFor } from "../src/wait.ts"

const STOP_KILL_MS = 5_000

async function healthyInTime(url: string, abort: AbortSignal): Promise<void> {
  const late = AbortSignal.timeout(60_000)
  await waitHealthy(url, AbortSignal.any([abort, late]))
  abort.throwIfAborted()
  if (late.aborted) throw new Error(`the gateway at ${url} did not start within 60 s`)
}

export type OrgKeys = {
  readonly organizationId: string
  readonly organizationName: string
  readonly keys: readonly string[]
}

export type PersonalGateway = {
  readonly url: string
  readonly instance: string
  readonly directory: string
  readonly tokenFile: string
  readonly listenAddress: string
  client: PersonClient
  connectConfig(): {
    readonly stage: "ci"
    readonly url: string
    readonly role: "surface"
    readonly surface: { readonly kind: "panel"; readonly instance: string }
    readonly client: {
      readonly id: string
      readonly version: string
      readonly platform: "node"
    }
    readonly profile: "product"
    readonly auth: { readonly credential: string }
  }
  restart(whileStopped: () => Promise<void>, abort: AbortSignal): Promise<void>
  close(): Promise<void>
}

export type OrgRelay = {
  readonly address: string
  close(): Promise<void>
}

async function stopChild(child: ChildProcessHandle): Promise<void> {
  if (child.pid <= 0 || child.exitStatus() !== undefined) return
  const processes = systemProcesses()
  processes.signalGroup(child.pid, "SIGTERM")
  let graceTimer: ReturnType<typeof setTimeout> | undefined
  try {
    await Promise.race([
      child.exited,
      new Promise<void>((resolve) => {
        graceTimer = setTimeout(resolve, STOP_GRACE_MS)
      }),
    ])
  } finally {
    if (graceTimer !== undefined) clearTimeout(graceTimer)
  }
  if (child.exitStatus() === undefined) {
    processes.signalGroup(child.pid, "SIGKILL")
    let killTimer: ReturnType<typeof setTimeout> | undefined
    try {
      await Promise.race([
        child.exited,
        new Promise<void>((resolve) => {
          killTimer = setTimeout(resolve, STOP_KILL_MS)
        }),
      ])
    } finally {
      if (killTimer !== undefined) clearTimeout(killTimer)
    }
  }
}

export async function linkGatewayToOrg(
  gatewayClient: PersonClient,
  personClient: PersonClient,
  principalId: string,
  keys: OrgKeys,
  relay: string,
): Promise<{ readonly gatewayKey: string }> {
  const { gatewayKey, proof, provedAtMs } =
    await gatewayClient.calls.organization.proveGateway({
      organizationId: keys.organizationId,
      person: principalId,
    })
  const registration = await personClient.calls.organization.attestGateway({
    gatewayKey,
    proof,
    provedAtMs,
  })
  await gatewayClient.calls.organization.link({
    organizationId: keys.organizationId,
    organizationName: keys.organizationName,
    keys: [...keys.keys],
    registration: registration.statement,
    relay,
  })
  return { gatewayKey }
}

export async function startOrgRelay(
  executable: string,
  env: Readonly<Record<string, string>>,
  keys: OrgKeys,
  abort: AbortSignal,
  explicitAddress?: string,
): Promise<OrgRelay> {
  const address = explicitAddress ?? `127.0.0.1:${await freePort()}`
  const [host, portText] = address.split(":")
  const port = Number(portText)
  const child = systemProcesses().spawn({
    command: executable,
    args: [
      "relay",
      "serve",
      "--listen",
      address,
      "--org",
      keys.organizationId,
      "--org-keys",
      keys.keys.join(","),
    ],
    env,
    tag: `eval-org-relay-${port}`,
  })
  try {
    await waitFor(
      () =>
        new Promise<boolean>((resolve, reject) => {
          if (child.exitStatus() !== undefined) {
            reject(new Error(`org relay exited early:\n${child.output()}`))
            return
          }
          const socket = connect(port, host)
          socket.once("connect", () => {
            socket.destroy()
            resolve(true)
          })
          socket.once("error", () => resolve(false))
        }),
      (listening) => listening,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      `org relay to listen on ${address}`,
    )
    return {
      address,
      close: () => stopChild(child),
    }
  } catch (error) {
    await stopChild(child)
    throw error
  }
}

export function writeNativeConfig(
  namespace: string,
  listenAddress: string,
  sourceConfigPath?: string,
): void {
  mkdirSync(namespace, { recursive: true, mode: 0o700 })
  const target = join(namespace, "config.json")
  const existingPath = sourceConfigPath ?? (existsSync(target) ? target : undefined)
  const base: Record<string, unknown> =
    existingPath && existsSync(existingPath)
      ? (JSON.parse(readFileSync(existingPath, "utf8")) as Record<string, unknown>)
      : {}
  const existingNative =
    typeof base.native === "object" && base.native !== null
      ? (base.native as Record<string, unknown>)
      : {}
  const merged = {
    ...base,
    native: {
      ...existingNative,
      listenAddress,
    },
  }
  writeFileSync(target, `${JSON.stringify(merged, null, 2)}\n`, {
    encoding: "utf8",
    mode: 0o600,
  })
}

export async function startPersonalGateway(
  options: {
    readonly executable: string
    readonly instance: string
    readonly configPath?: string
  },
  abort: AbortSignal,
): Promise<PersonalGateway> {
  if (!existsSync(options.executable))
    throw new Error(`gateway binary not found: ${options.executable}`)

  const directory = mkdtempSync(join(tmpdir(), `nessa-eval-${options.instance}-`))
  const processes = systemProcesses()
  let child: ChildProcessHandle | undefined
  let client: PersonClient | undefined

  try {
    const port = await freePort()
    const listenPort = await freePort()
    const listenAddress = `127.0.0.1:${listenPort}`
    const env = gatewayEnvironment(
      {
        port,
        instance: options.instance,
      },
      directory,
      process.env,
    )
    const tokenFile = provisionOwner(
      options.executable,
      env,
      directory,
      (command, args, runEnv) =>
        processes.run(command, args, runEnv, `eval-init-${options.instance}`),
    )
    const namespace = join(directory, env.NESSA_STAGE, "instances", env.NESSA_INSTANCE)
    writeNativeConfig(namespace, listenAddress, options.configPath)

    const url = `http://127.0.0.1:${port}`
    const startServer = async (signal: AbortSignal) => {
      const started = processes.spawn({
        command: options.executable,
        args: ["server"],
        env,
        tag: `eval-personal-${options.instance}-${port}`,
      })
      child = started
      await healthyInTime(url, signal)
    }

    const connectOwner = async (): Promise<PersonClient> => {
      const { NessaClient } = await loadClient()
      return NessaClient.connect({
        stage: "ci",
        url: `${url.replace(/^http/, "ws")}/session`,
        role: "surface",
        surface: { kind: "panel", instance: options.instance },
        client: { id: options.instance, version: "0.1.0", platform: "node" },
        profile: "product",
        auth: { credential: readFileSync(tokenFile, "utf8").trim() },
      })
    }

    await startServer(abort)
    client = await connectOwner()

    const handle: PersonalGateway = {
      url,
      instance: options.instance,
      directory,
      tokenFile,
      listenAddress,
      client,
      connectConfig: () => ({
        stage: "ci",
        url: `${url.replace(/^http/, "ws")}/session`,
        role: "surface",
        surface: { kind: "panel", instance: `${options.instance}-window` },
        client: {
          id: `${options.instance}-window`,
          version: "0.1.0",
          platform: "node",
        },
        profile: "product",
        auth: { credential: readFileSync(tokenFile, "utf8").trim() },
      }),
      async restart(whileStopped, signal) {
        try {
          client?.close()
        } catch (error) {
          void error
        }
        client = undefined
        if (child) await stopChild(child)
        try {
          await whileStopped()
        } finally {
          await startServer(signal)
        }
        handle.client = await connectOwner()
        client = handle.client
      },
      async close() {
        try {
          client?.close()
        } finally {
          try {
            if (child) await stopChild(child)
          } finally {
            rmSync(directory, { recursive: true, force: true })
          }
        }
      },
    }
    return handle
  } catch (error) {
    try {
      client?.close()
    } finally {
      try {
        if (child) await stopChild(child)
      } finally {
        rmSync(directory, { recursive: true, force: true })
      }
    }
    throw error
  }
}

export type HostedOrgGateway = {
  readonly url: string
  readonly idp: HostedIdentityProvider
  close(): Promise<void>
}

export async function startHostedOrgGateway(
  options: {
    readonly executable: string
    readonly instance: string
    readonly environment?: Readonly<Record<string, string>>
    readonly oidc?: HostedOidcOptions
    readonly configPath?: string
  },
  abort: AbortSignal,
): Promise<HostedOrgGateway> {
  if (!existsSync(options.executable))
    throw new Error(`gateway binary not found: ${options.executable}`)

  const directory = mkdtempSync(join(tmpdir(), `nessa-eval-${options.instance}-`))
  const processes = systemProcesses()
  let idp: HostedIdentityProvider | undefined
  let child: ChildProcessHandle | undefined

  try {
    idp = await startHostedOidc(options.oidc)
    const port = await freePort()
    const listenPort = await freePort()
    const env = gatewayEnvironment(
      {
        port,
        instance: options.instance,
        environment: {
          ...idp.environment(),
          ...options.environment,
        },
      },
      directory,
      process.env,
    )
    provisionOwner(options.executable, env, directory, (command, args, runEnv) =>
      processes.run(command, args, runEnv, `eval-init-${options.instance}`),
    )
    const namespace = join(directory, env.NESSA_STAGE, "instances", env.NESSA_INSTANCE)
    writeNativeConfig(namespace, `127.0.0.1:${listenPort}`, options.configPath)

    const url = `http://127.0.0.1:${port}`
    child = processes.spawn({
      command: options.executable,
      args: ["server"],
      env,
      tag: `eval-hosted-org-${options.instance}-${port}`,
    })
    await healthyInTime(url, abort)

    const heldIdp = idp
    const heldChild = child
    return {
      url,
      idp: heldIdp,
      async close() {
        try {
          await stopChild(heldChild)
        } finally {
          try {
            await heldIdp.close()
          } finally {
            rmSync(directory, { recursive: true, force: true })
          }
        }
      },
    }
  } catch (error) {
    try {
      if (child) await stopChild(child)
    } finally {
      try {
        await idp?.close()
      } finally {
        rmSync(directory, { recursive: true, force: true })
      }
    }
    throw error
  }
}
