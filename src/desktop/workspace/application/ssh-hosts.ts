import {
  heldForwards,
  newerForward,
  readHostListing,
  refusalOf,
  sshHostRows,
  type HostListing,
  type SshForwardView,
  type SshHostAction,
  type SshHostButton,
  type SshHostRow,
  type SshHostFailure,
  type SshHostRun,
  type SshRegistration,
} from "../model/ssh-hosts"
import type { GatewayConnectionState, GatewaySnapshot } from "../model/gateway-id"
import type { SshGatewayInput } from "./gateway-registry"

export interface SshHostsPorts {
  readonly registrations: () => Promise<readonly SshRegistration[]>
  readonly onRegistrationsChanged?: (changed: () => void) => () => void
  readonly credential: (registrationId: string) => Promise<string>
  readonly appVersion: () => Promise<string | undefined>
  readonly forwards: {
    hold(
      hosts: readonly { gatewayId: string; sshAlias: string; localPort: number }[],
    ): Promise<readonly SshForwardView[]>
    retry(gatewayId: string): Promise<void>
    onChanged(changed: (view: SshForwardView) => void): Promise<() => void>
  }
  readonly run: (action: "list" | SshHostAction, alias?: string) => Promise<unknown>
  readonly open: (alias: string) => Promise<void>
  readonly registry: {
    syncSshHosts(hosts: readonly SshGatewayInput[]): void
    subscribe(listener: (gateways: readonly GatewaySnapshot[]) => void): () => void
  }
  readonly warn?: (message: string) => void
  readonly failed?: (failure: SshHostFailure) => void
  readonly succeeded?: (alias: string, action: SshHostAction | "open") => void
}

export interface SshHostsView {
  readonly listed: boolean
  readonly rows: readonly SshHostRow[]
}

export interface SshHostsController {
  sync(): Promise<void>
  list(): Promise<void>
  view(): SshHostsView
  subscribe(listener: (view: SshHostsView) => void): () => void
  press(button: SshHostButton, alias: string): Promise<void>
  dispose(): void
}

const actionOf: Partial<Record<SshHostButton, SshHostAction>> = {
  add: "add",
  addAgain: "add",
  update: "update",
  remove: "remove",
}

export interface SshHosts extends SshHostsController {
  registered(): readonly string[] | undefined
}

export function createSshHosts(ports: SshHostsPorts): SshHosts {
  const listeners = new Set<(view: SshHostsView) => void>()
  let listing: readonly HostListing[] | undefined
  let registrations: readonly SshRegistration[] = []
  let registered: readonly string[] | undefined
  let forwards = new Map<string, SshForwardView>()
  let statuses = new Map<string, GatewayConnectionState>()
  const runs = new Map<string, SshHostRun>()
  let appVersion: string | undefined
  let disposed = false
  let syncing: Promise<void> | null = null
  let syncAgain = false
  let reading: Promise<void> | null = null
  let handed: readonly SshGatewayInput[] = []

  function fail(alias: string, run: Extract<SshHostRun, { kind: "failed" }>): void {
    runs.set(alias, run)
    ports.failed?.({ alias, action: run.action, code: run.code, detail: run.detail })
  }

  function hand(hosts: readonly SshGatewayInput[]): void {
    handed = hosts
    ports.registry.syncSshHosts(hosts)
  }

  function view(): SshHostsView {
    return {
      listed: listing !== undefined,
      rows: sshHostRows({
        listing: listing ?? [],
        registrations,
        forwards,
        statuses,
        runs,
        appVersion,
      }),
    }
  }

  function changed(): void {
    if (disposed) return
    const next = view()
    for (const listener of listeners) listener(next)
  }

  const unsubscribeRegistry = ports.registry.subscribe((gateways) => {
    const next = new Map<string, GatewayConnectionState>()
    for (const gateway of gateways)
      if (gateway.sshHost) next.set(gateway.gatewayId, gateway.status)
    statuses = next
    changed()
  })

  const unsubscribeRegistrations = ports.onRegistrationsChanged?.(() => {
    if (!disposed) void sync()
  })

  let unlisten: (() => void) | null = null
  void ports.forwards
    .onChanged((report) => {
      if (disposed) return
      forwards.set(report.gatewayId, newerForward(forwards.get(report.gatewayId), report))
      changed()
      if (
        report.phase === "removed" &&
        registrations.some((each) => each.gatewayId === report.gatewayId)
      )
        void sync()
    })
    .then((stop) => {
      if (disposed) stop()
      else unlisten = stop
    })

  async function syncOnce(): Promise<void> {
    const [read, version] = await Promise.all([
      ports.registrations(),
      appVersion === undefined ? ports.appVersion() : Promise.resolve(appVersion),
    ])
    if (disposed) return
    appVersion = version
    registered = read.map(({ gatewayId }) => gatewayId)
    const kept = handed.filter((host) =>
      read.some(
        (each) =>
          each.gatewayId === host.gatewayId &&
          each.remoteGatewayId === host.registrationId,
      ),
    )
    if (kept.length !== handed.length) hand(kept)
    const answer = await ports.forwards.hold(
      read.map(({ gatewayId, sshAlias, localPort }) => ({
        gatewayId,
        sshAlias,
        localPort,
      })),
    )
    if (disposed) return
    const bound = new Map(answer.map((each) => [each.gatewayId, each.port]))
    const hosts = await Promise.all(
      read
        .filter((each) => bound.has(each.gatewayId))
        .map(async (each): Promise<SshGatewayInput> => ({
          gatewayId: each.gatewayId,
          alias: each.sshAlias,
          registrationId: each.remoteGatewayId,
          url: `ws://127.0.0.1:${bound.get(each.gatewayId)}`,
          credential: await ports.credential(each.remoteGatewayId),
        })),
    )
    if (disposed) return
    registrations = read
    forwards = heldForwards(forwards, answer)
    hand(hosts)
    changed()
  }

  function sync(): Promise<void> {
    if (syncing) {
      syncAgain = true
      return syncing
    }
    syncing = (async () => {
      try {
        do {
          syncAgain = false
          try {
            await syncOnce()
          } catch (error) {
            ports.warn?.(`SSH hosts could not be read: ${messageOf(error)}`)
          }
        } while (syncAgain && !disposed)
      } finally {
        syncing = null
      }
    })()
    return syncing
  }

  function list(): Promise<void> {
    if (reading) return reading
    reading = (async () => {
      try {
        const receipt = await ports.run("list")
        if (disposed) return
        listing = readHostListing(receipt)
        changed()
      } catch (error) {
        if (listing === undefined) listing = []
        ports.warn?.(`The ssh config could not be read: ${messageOf(error)}`)
        changed()
      } finally {
        reading = null
      }
    })()
    return reading
  }

  async function press(button: SshHostButton, alias: string): Promise<void> {
    if (disposed || runs.get(alias)?.kind === "running") return
    if (button === "retry") {
      const gatewayId = registrations.find((each) => each.sshAlias === alias)?.gatewayId
      runs.delete(alias)
      changed()
      if (gatewayId) await ports.forwards.retry(gatewayId)
      return
    }
    if (button === "open") {
      try {
        runs.delete(alias)
        await ports.open(alias)
        ports.succeeded?.(alias, "open")
      } catch (error) {
        fail(alias, {
          kind: "failed",
          action: "open",
          code: "error",
          detail: messageOf(error),
        })
      }
      changed()
      return
    }
    const action = actionOf[button]
    if (!action) return
    runs.set(alias, { kind: "running", action })
    changed()
    try {
      const forgot =
        button === "addAgain" ? refusalOf(await ports.run("remove", alias)) : undefined
      const refused = forgot ?? refusalOf(await ports.run(action, alias))
      if (refused)
        fail(alias, { kind: "failed", action, code: refused.code, detail: refused.text })
      else {
        runs.delete(alias)
        ports.succeeded?.(alias, action)
      }
    } catch (error) {
      fail(alias, { kind: "failed", action, code: "error", detail: messageOf(error) })
    }
    changed()
    await Promise.all([sync(), list()])
  }

  return {
    sync,
    list,
    registered: () => registered,
    view,
    subscribe(listener) {
      listeners.add(listener)
      listener(view())
      return () => {
        listeners.delete(listener)
      }
    },
    press,
    dispose() {
      disposed = true
      listeners.clear()
      unsubscribeRegistry()
      unsubscribeRegistrations?.()
      unlisten?.()
    },
  }
}

function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message
  if (typeof error === "string") return error
  return "Something went wrong"
}
