/**
 * Multi-gateway registry adapter (`GatewayRegistryPort`) managing the local
 * host gateway alongside 0..N remote `nessa-server` gateways over `wss://`
 * (ADR 1417, #1419).
 *
 * Responsibilities:
 * - Holds the local `GatewaySource` / `TerminalSource` / `ChannelSource` entry
 *   under `LOCAL_GATEWAY_ID` (never persisted to browser storage).
 * - Restores persisted non-secret metadata from `RemoteGatewayStore` and reads
 *   credentials from `RemoteGatewayCredentialStore` (never from `localStorage`).
 * - Verifies handshake + non-empty, non-local `productSession.gatewayId` before
 *   persisting on `add()`, deduplicating by stable `gatewayId` (G7, M6).
 * - Each remote entry's status has one owner, the reducer in
 *   `../../model/gateway-entry` (#1531). Every client and source event, every
 *   cloud answer and every press is an event for it, and this adapter only
 *   runs the effects it returns: mount, close the mount, look up, wake, sleep,
 *   delete, remove. The design and its checked models are
 *   `docs/state/services/desktop/workspace/gateway-entry.md` and
 *   `gateway-entry-cloud-box.md`.
 * - A mount is one `gatewaySource` with the clients it makes. Its events carry
 *   its version, and a new mount (Reconnect, a new address, a woken box, a
 *   failed sleep) makes everything the old one still says stale.
 * - Calls `source.dispose()` and closes sockets on `remove()`, re-pair
 *   `add()`, and `dispose()` (G11, B3).
 */
import {
  NessaClient,
  NessaGatewayIdentityError,
  type AttachmentApi,
  type ConnectionState,
  type NessaClient as NessaClientType,
} from "@nessa/client"
import { isSignedOut } from "../../../../session"
import {
  LOCAL_GATEWAY_ID,
  normalizeGatewayUrl,
  removeRemoteGateway,
  upsertRemoteGateway,
  type GatewaySnapshot,
  type PersistedRemoteGateway,
} from "../../model/gateway-id"
import {
  GatewayRegistryError,
  type AddGatewayInput,
  type CreateCloudBoxInput,
  type GatewayRegistryPort,
} from "../../application/gateway-registry"
import type {
  ChannelSource,
  TerminalSource,
  WorkspaceSource,
} from "../../application/ports"
import {
  inMemoryGatewayCredentialStore,
  type RemoteGatewayCredentialStore,
  type RemoteGatewayStore,
} from "../storage/gateway-store"
import {
  gatewaySource,
  type GatewayClient,
  type GatewaySource,
  type ImageBytes,
} from "./gateway-source"
import { terminalGateway, type TerminalClient } from "./terminal-gateway"
import { channelGateway } from "./channel-gateway"
import type { ManagedWorkspaceGateway } from "./multi-gateway-source"
import type { ManagedTerminalGateway } from "./multi-terminal-gateway"
import type { ManagedChannelGateway } from "./multi-channel-gateway"
import {
  gatewayEntryHeld,
  gatewayEntryView,
  initialGatewayEntry,
  stepGatewayEntry,
  type CloudBoxRecordedState,
  type GatewayEntryAbilities,
  type GatewayEntryEffect,
  type GatewayEntryEvent,
  type GatewayEntryState,
  type GatewayEntryStep,
} from "../../model/gateway-entry"

export {
  CLOUD_BOX_AUTO_WAKES,
  CLOUD_BOX_FIND_INTERVAL_MS,
  type CloudBoxRecordedState,
} from "../../model/gateway-entry"

export type RemoteClient = GatewayClient &
  TerminalClient & {
    readonly attachments: AttachmentApi
    readonly productSession?: { readonly gatewayId: string }
    readonly connectionState?: ConnectionState
    onConnectionStateChange?(listener: (state: ConnectionState) => void): () => void
    close(): void | Promise<void>
  }

/** The returned client's recovered transports must keep its authenticated gateway ID. */
export type RemoteClientConnector = (params: {
  readonly url: string
  readonly credential: string
}) => Promise<RemoteClient>

/** Process-boundary port for persistent Cloud Box VM lifecycle orchestration (#1420). */
export interface CloudBoxesLifecyclePort {
  /**
   * Create, or finish creating, the box the caller named by `boxId`. The same
   * `boxId` asked again resumes that creation on the gateway, so a lost answer
   * or a failed enrollment is retried, never answered with a second VM.
   * Rejects with an error whose `refusal` names a gateway refusal code, or
   * none for a transport failure or a timeout.
   */
  create(input: CreateCloudBoxInput & { readonly boxId: string }): Promise<{
    readonly boxId: string
    readonly name: string
    readonly cloud: "boat" | "agent37"
    readonly url: string
    readonly credential: string
  }>
  wake(boxId: string): Promise<{ readonly url: string }>
  /**
   * The box's state as the gateway that made it last recorded it. `undefined`
   * for a box that gateway does not hold.
   */
  state(boxId: string): Promise<CloudBoxRecordedState | undefined>
  sleep(boxId: string): Promise<void>
  delete(boxId: string): Promise<void>
}

export interface GatewayRegistryOptions {
  readonly local: {
    readonly label: string
    readonly url: string
    readonly workspace: WorkspaceSource
    readonly terminals: TerminalSource
    readonly channels: ChannelSource
  }
  readonly store: RemoteGatewayStore
  /** Process-boundary credential store seam (defaults to in-memory, never localStorage). */
  readonly credentialStore?: RemoteGatewayCredentialStore
  readonly now: () => number
  readonly after: (ms: number, run: () => void) => () => void
  readonly newId?: () => string
  /** Attachment byte reader + digest for remote conversations (Codex P2). */
  readonly imageBytes?: ImageBytes
  /** Injectable connector seam for tests; defaults to `NessaClient.connect`. */
  readonly connectRemote?: RemoteClientConnector
  /** Optional wake provider seam for sleeping Cloud VM gateways (Phase 3). */
  readonly wakeGateway?: (gatewayId: string) => Promise<void>
  /** Optional Cloud Box orchestration port backed by `cloud.boxes.*` (#1420). */
  readonly cloudBoxes?: CloudBoxesLifecyclePort
}

/** One mount: a connection source and the client it holds now. */
interface Mount {
  readonly version: number
  readonly source: GatewaySource<RemoteClient>
  readonly terminals: TerminalSource
  readonly channels: ChannelSource
  client: RemoteClient | null
  unsubState: (() => void) | null
  closed: boolean
}

/** A wake, sleep or delete the entry is held for, and who waits on it. */
interface Flight {
  readonly promise: Promise<void>
  readonly settle: (error?: unknown) => void
}

interface ManagedRemoteEntry {
  record: PersistedRemoteGateway
  machine: GatewayEntryState
  updatedAtMs: number
  mount: Mount
  disposed: boolean
  flight: Flight | null
}

function defaultConnectRemote(params: {
  readonly url: string
  readonly credential: string
}): Promise<RemoteClient> {
  return NessaClient.connect({
    url: params.url,
    pinGatewayIdentity: true,
    auth: { credential: params.credential },
    role: "surface",
    surface: { kind: "desktop", instance: crypto.randomUUID() },
    client: { id: "nessa-desktop-remote", version: "0.1.0", platform: "browser" },
  }) as unknown as Promise<RemoteClient>
}

/** How many times `createCloudBox` asks for the same box before giving up. */
export const CLOUD_BOX_CREATE_ATTEMPTS = 3

/** Gateway refusals that asking again with the same box id cannot change. */
const FINAL_CLOUD_BOX_REFUSALS: ReadonlySet<string> = new Set([
  "invalid_request",
  "vault_locked",
  "cloud_not_configured",
  "cloud_box_already_exists",
  "cloud_box_not_active",
  "cloud_box_admission_refused",
])

function isFinalCloudBoxRefusal(error: unknown): boolean {
  const refusal =
    typeof error === "object" && error !== null && "refusal" in error
      ? (error as { refusal?: unknown }).refusal
      : undefined
  return typeof refusal === "string" && FINAL_CLOUD_BOX_REFUSALS.has(refusal)
}

function isAuthError(error: unknown): boolean {
  return isSignedOut(error)
}

function messageOf(error: unknown, fallback: string): string {
  return error instanceof Error && error.message !== "" ? error.message : fallback
}

const CREDENTIALS_REJECTED = "Credentials were rejected — re-pair this gateway."
const REPAIR_TO_RECONNECT = "Re-pair this gateway to reconnect."
const BUSY =
  "This gateway is waking, going to sleep or being deleted; wait until it finishes."

export type ManagedDesktopGateway = ManagedWorkspaceGateway &
  ManagedTerminalGateway &
  ManagedChannelGateway

export interface DesktopGatewayRegistry extends GatewayRegistryPort {
  entries(): readonly ManagedDesktopGateway[]
  entry(gatewayId: string): ManagedDesktopGateway | undefined
  remoteAttachmentApi(gatewayId: string): Promise<AttachmentApi>
  onTopologyChange(listener: () => void): () => void
}

/**
 * Create the Desktop's multi-gateway registry.
 */
export function createGatewayRegistry(
  options: GatewayRegistryOptions,
): DesktopGatewayRegistry {
  const connectRemote = options.connectRemote ?? defaultConnectRemote
  const credentialStore = options.credentialStore ?? inMemoryGatewayCredentialStore()
  const newId = options.newId ?? (() => crypto.randomUUID())
  const listeners = new Set<(gateways: readonly GatewaySnapshot[]) => void>()
  const topologyListeners = new Set<() => void>()
  const remotes = new Map<string, ManagedRemoteEntry>()
  let registryDisposed = false
  let localLabel = options.local.label
  let persisted: readonly PersistedRemoteGateway[] = options.store.read()

  const localEntry = (): ManagedDesktopGateway => ({
    gatewayId: LOCAL_GATEWAY_ID,
    label: localLabel,
    status: "connected",
    workspace: options.local.workspace,
    terminals: options.local.terminals,
    channels: options.local.channels,
  })

  function snapshotOf(entry: ManagedRemoteEntry): GatewaySnapshot {
    const view = gatewayEntryView(entry.machine)
    return {
      gatewayId: entry.record.gatewayId,
      label: entry.record.label,
      url: entry.record.url,
      isLocal: false,
      status: view.status,
      detail: view.detail,
      serverGatewayId: entry.record.gatewayId,
      ...(entry.record.cloudBox ? { cloudBox: entry.record.cloudBox } : {}),
      updatedAtMs: entry.updatedAtMs,
    }
  }

  function listSnapshots(): readonly GatewaySnapshot[] {
    const localSnapshot: GatewaySnapshot = {
      gatewayId: LOCAL_GATEWAY_ID,
      label: localLabel,
      url: options.local.url,
      isLocal: true,
      status: "connected",
      updatedAtMs: options.now(),
    }
    return [localSnapshot, ...Array.from(remotes.values(), snapshotOf)]
  }

  function notifySnapshots(): void {
    const snapshots = listSnapshots()
    for (const listener of listeners) {
      listener(snapshots)
    }
  }

  function notifyTopology(): void {
    notifySnapshots()
    for (const listener of topologyListeners) {
      listener()
    }
  }

  function abilitiesOf(entry: ManagedRemoteEntry): GatewayEntryAbilities {
    const canFind = Boolean(entry.record.cloudBox?.boxId && options.cloudBoxes)
    return { canFind, canWake: canFind || Boolean(options.wakeGateway) }
  }

  /** Whether `entry` is still the one the registry holds for its gateway. */
  function live(entry: ManagedRemoteEntry): boolean {
    return !entry.disposed && remotes.get(entry.record.gatewayId) === entry
  }

  function closeMount(mount: Mount): void {
    if (mount.closed) return
    mount.closed = true
    mount.unsubState?.()
    mount.unsubState = null
    try {
      mount.source.dispose()
    } catch {
      // Disposing an already-disposed source is harmless.
    }
    if (mount.client) {
      try {
        void mount.client.close()
      } catch {
        // Closing an already-closed socket is harmless.
      }
      mount.client = null
    }
  }

  function disposeRemoteEntry(entry: ManagedRemoteEntry): void {
    entry.disposed = true
    closeMount(entry.mount)
  }

  /**
   * The one way an entry's status changes: give its reducer an event and
   * run what it returns.
   */
  function dispatch(
    entry: ManagedRemoteEntry,
    event: GatewayEntryEvent,
  ): GatewayEntryStep {
    if (entry.disposed) return { state: entry.machine, effects: [], refused: "removed" }
    const before = entry.machine
    const step = stepGatewayEntry(before, event, abilitiesOf(entry), options.now())
    if (step.state === before) return step
    entry.machine = step.state
    entry.updatedAtMs = options.now()
    const wasStatus = gatewayEntryView(before).status
    for (const effect of step.effects) run(entry, effect)
    if (!remotes.has(entry.record.gatewayId) && entry.disposed) return step
    // Topology moves when a source starts serving or a mount changes. A
    // connection that drops keeps its mount: its open views follow the
    // source's next client instead of being rebound.
    const topology =
      (gatewayEntryView(step.state).status === "connected" &&
        wasStatus !== "connected") ||
      step.effects.some(
        (effect) => effect.kind === "mount" || effect.kind === "closeMount",
      )
    if (topology) notifyTopology()
    else notifySnapshots()
    return step
  }

  function run(entry: ManagedRemoteEntry, effect: GatewayEntryEffect): void {
    switch (effect.kind) {
      case "mount": {
        closeMount(entry.mount)
        entry.mount = makeMount(entry, effect.version)
        void entry.mount.source.connected().catch(() => {
          // Its failure is an event for the reducer, sent by `connect()`.
        })
        return
      }
      case "closeMount":
        closeMount(entry.mount)
        return
      case "lookup":
        lookup(entry, effect.ticket)
        return
      case "wake":
        fly(entry, () => performWake(entry))
        return
      case "sleep":
        fly(entry, () => performSleep(entry))
        return
      case "delete":
        fly(entry, () => performDelete(entry))
        return
      case "remove":
        forget(entry)
        return
    }
  }

  /** Start the wake, sleep or delete the entry is now held for. */
  function fly(entry: ManagedRemoteEntry, perform: () => Promise<void>): void {
    let settle!: (error?: unknown) => void
    const promise = new Promise<void>((resolve, reject) => {
      settle = (error) => (error === undefined ? resolve() : reject(error))
    })
    // An auto-wake has nobody waiting; its failure is on the row.
    promise.catch(() => {})
    const flight: Flight = { promise, settle }
    entry.flight = flight
    void perform().then(
      () => {
        if (entry.flight === flight) entry.flight = null
        flight.settle()
      },
      (error: unknown) => {
        if (entry.flight === flight) entry.flight = null
        flight.settle(error)
      },
    )
  }

  /** The promise of the flight a press started, if it started one. */
  function flightOf(entry: ManagedRemoteEntry, step: GatewayEntryStep): Promise<void> {
    if (step.refused === "auth-refused") {
      return Promise.reject(
        new GatewayRegistryError("auth-refused", gatewayEntryView(entry.machine).detail),
      )
    }
    if (step.refused === "busy") {
      return Promise.reject(new GatewayRegistryError("offline", BUSY))
    }
    if (step.refused === "removed") {
      return Promise.reject(new GatewayRegistryError("not-found", "Unknown gateway"))
    }
    const started = step.effects.some(
      (effect) =>
        effect.kind === "wake" || effect.kind === "sleep" || effect.kind === "delete",
    )
    return started && entry.flight ? entry.flight.promise : Promise.resolve()
  }

  /** Ask the gateway that made the box where it is. */
  function lookup(entry: ManagedRemoteEntry, ticket: number): void {
    const boxId = entry.record.cloudBox?.boxId
    const cloudBoxes = options.cloudBoxes
    if (!boxId || !cloudBoxes) return
    void cloudBoxes.state(boxId).then(
      (state) => {
        if (live(entry)) dispatch(entry, { kind: "lookupAnswered", ticket, state })
      },
      (error: unknown) => {
        if (!live(entry)) return
        dispatch(entry, {
          kind: "lookupFailed",
          ticket,
          detail: `Could not ask where this Cloud Box runs: ${messageOf(error, "no answer")}`,
        })
      },
    )
  }

  async function performWake(entry: ManagedRemoteEntry): Promise<void> {
    const gatewayId = entry.record.gatewayId
    const boxId = entry.record.cloudBox?.boxId
    try {
      if (boxId && options.cloudBoxes) {
        // Which gateway answers at the woken address is checked by the new
        // mount's handshake against this entry's gatewayId.
        const woken = await options.cloudBoxes.wake(boxId)
        const url = normalizeGatewayUrl(woken.url)
        if (!url) {
          throw new GatewayRegistryError(
            "invalid-url",
            "Woken Cloud Box returned an invalid endpoint URL.",
          )
        }
        if (live(entry) && url !== entry.record.url) saveUrl(entry, url)
      } else if (options.wakeGateway) {
        await options.wakeGateway(gatewayId)
      }
    } catch (error) {
      if (live(entry)) {
        dispatch(entry, {
          kind: "wakeFailed",
          detail: messageOf(error, "Could not wake gateway"),
        })
      }
      throw error
    }
    if (live(entry)) dispatch(entry, { kind: "wakeAnswered" })
  }

  async function performSleep(entry: ManagedRemoteEntry): Promise<void> {
    const boxId = entry.record.cloudBox?.boxId
    if (!boxId || !options.cloudBoxes) return
    try {
      await options.cloudBoxes.sleep(boxId)
    } catch (error) {
      if (live(entry)) {
        dispatch(entry, {
          kind: "sleepFailed",
          detail: messageOf(error, "Could not sleep"),
        })
      }
      throw error
    }
    if (live(entry)) dispatch(entry, { kind: "sleepAnswered" })
  }

  async function performDelete(entry: ManagedRemoteEntry): Promise<void> {
    const gatewayId = entry.record.gatewayId
    const boxId = entry.record.cloudBox?.boxId
    if (!boxId || !options.cloudBoxes) return
    try {
      await options.cloudBoxes.delete(boxId)
    } catch (error) {
      if (live(entry)) {
        dispatch(entry, {
          kind: "deleteFailed",
          detail: messageOf(error, "Could not delete"),
        })
      }
      throw error
    }
    if (registryDisposed) {
      // The registry is gone, but the box is: forget its record anyway.
      credentialStore.remove(gatewayId)
      persisted = removeRemoteGateway(persisted, gatewayId)
      options.store.write(persisted)
      return
    }
    if (live(entry)) dispatch(entry, { kind: "deleteAnswered" })
  }

  function saveUrl(entry: ManagedRemoteEntry, url: string): void {
    entry.record = { ...entry.record, url }
    persisted = upsertRemoteGateway(persisted, entry.record)
    options.store.write(persisted)
  }

  /** Dispose `entry` and forget it, its credential and its record. */
  function forget(entry: ManagedRemoteEntry): void {
    const gatewayId = entry.record.gatewayId
    disposeRemoteEntry(entry)
    if (remotes.get(gatewayId) === entry) remotes.delete(gatewayId)
    credentialStore.remove(gatewayId)
    persisted = removeRemoteGateway(persisted, gatewayId)
    options.store.write(persisted)
    notifyTopology()
  }

  function createEntry(
    record: PersistedRemoteGateway,
    preconnected?: RemoteClient,
  ): ManagedRemoteEntry {
    const hasCredential = credentialStore.read(record.gatewayId) !== null
    const entry: ManagedRemoteEntry = {
      record,
      machine: initialGatewayEntry({ hasCredential, connected: Boolean(preconnected) }),
      updatedAtMs: options.now(),
      mount: undefined as unknown as Mount,
      disposed: false,
      flight: null,
    }
    entry.mount = makeMount(entry, 0, preconnected)
    if (entry.machine.phase === "refused") {
      // R2-M1: halt retry timers immediately when restored without a credential.
      closeMount(entry.mount)
    }
    return entry
  }

  /**
   * Make mount `version` of `entry`. Everything it reports carries its
   * version, and only reaches the reducer while it is the entry's mount.
   */
  function makeMount(
    entry: ManagedRemoteEntry,
    version: number,
    preconnected?: RemoteClient,
  ): Mount {
    let initialClient: RemoteClient | null = preconnected ?? null
    const current = () => !entry.disposed && entry.mount === mount && !mount.closed
    const say = (event: GatewayEntryEvent) => {
      if (current()) dispatch(entry, event)
    }

    /** Follow `client`: the mount's previous client no longer speaks. */
    const bindClientState = (client: RemoteClient) => {
      mount.unsubState?.()
      mount.unsubState = null
      mount.client = client
      if (!client.onConnectionStateChange) return
      mount.unsubState = client.onConnectionStateChange((state) => {
        if (state.status === "connected") {
          say({ kind: "connected", mount: version })
        } else if (state.status === "reconnecting") {
          say({ kind: "reconnecting", mount: version })
        } else if (state.status === "closed") {
          if (isAuthError(state.error)) {
            say({ kind: "authRefused", mount: version, detail: CREDENTIALS_REJECTED })
          } else if (state.error instanceof NessaGatewayIdentityError) {
            say({ kind: "wrongGateway", mount: version, detail: state.error.message })
          } else {
            say({
              kind: "lost",
              mount: version,
              detail: messageOf(state.error, "The connection closed."),
            })
          }
        }
      })
    }

    const connect = async (): Promise<RemoteClient> => {
      if (!current()) {
        throw new GatewayRegistryError("offline", "Gateway was removed")
      }
      if (entry.machine.phase === "refused") {
        throw new GatewayRegistryError(
          "auth-refused",
          gatewayEntryView(entry.machine).detail,
        )
      }
      if (initialClient) {
        const reused = initialClient
        initialClient = null
        return reused
      }
      const credential = credentialStore.read(entry.record.gatewayId)
      if (!credential) {
        say({ kind: "authRefused", mount: version, detail: REPAIR_TO_RECONNECT })
        throw new GatewayRegistryError("auth-refused", REPAIR_TO_RECONNECT)
      }
      let client: RemoteClient
      try {
        client = await connectRemote({ url: entry.record.url, credential })
      } catch (error) {
        if (error instanceof NessaGatewayIdentityError) {
          say({ kind: "wrongGateway", mount: version, detail: error.message })
          throw new GatewayRegistryError("connect-failed", error.message)
        }
        if (isAuthError(error)) {
          say({ kind: "authRefused", mount: version, detail: CREDENTIALS_REJECTED })
          throw error
        }
        say({
          kind: "lost",
          mount: version,
          detail: messageOf(error, "Could not reach gateway"),
        })
        throw error
      }
      if (!current()) {
        void client.close()
        throw new GatewayRegistryError("offline", "Gateway was removed")
      }
      const reportedGatewayId = client.productSession?.gatewayId?.trim() ?? ""
      if (reportedGatewayId !== entry.record.gatewayId) {
        try {
          void client.close()
        } catch {
          // Ignore close failure on rejected identity.
        }
        const error = new NessaGatewayIdentityError()
        say({ kind: "wrongGateway", mount: version, detail: error.message })
        throw new GatewayRegistryError("connect-failed", error.message)
      }
      bindClientState(client)
      say({ kind: "connected", mount: version })
      return client
    }

    const source = gatewaySource({
      connect,
      clock: { now: options.now, after: options.after },
      imageBytes: options.imageBytes,
    })
    const mount: Mount = {
      version,
      source,
      terminals: terminalGateway({
        connected: source.connected,
        followClient: source.followClient,
        newId,
      }),
      channels: channelGateway({
        connected: () => source.connected() as unknown as Promise<NessaClientType>,
      }),
      client: null,
      unsubState: null,
      closed: false,
    }
    if (preconnected) bindClientState(preconnected)
    return mount
  }

  for (const record of persisted) {
    remotes.set(record.gatewayId, createEntry(record))
  }

  const registry: DesktopGatewayRegistry = {
    list: listSnapshots,

    subscribe(listener) {
      listeners.add(listener)
      listener(listSnapshots())
      return () => {
        listeners.delete(listener)
      }
    },

    async add(input: AddGatewayInput): Promise<GatewaySnapshot> {
      const label = input.label.trim()
      if (label === "") {
        throw new GatewayRegistryError("invalid-label", "Give this gateway a name.")
      }
      const url = normalizeGatewayUrl(input.url)
      if (url === null) {
        throw new GatewayRegistryError(
          "invalid-url",
          "Use wss:// for remote gateways (ws:// is allowed only for 127.0.0.1 or [::1]).",
        )
      }
      const credential = input.credential.trim()
      if (credential === "") {
        throw new GatewayRegistryError(
          "invalid-credential",
          "Enter a device credential or token.",
        )
      }

      if (registryDisposed) {
        throw new GatewayRegistryError("offline", "Gateway registry was disposed.")
      }

      // G7: Verify connectivity and handshake before persisting anything.
      let client: RemoteClient
      try {
        client = await connectRemote({ url, credential })
      } catch (error) {
        if (isAuthError(error)) {
          throw new GatewayRegistryError(
            "auth-refused",
            "The gateway rejected this credential. Check the token or re-pair.",
          )
        }
        throw new GatewayRegistryError(
          "connect-failed",
          error instanceof Error ? error.message : "Could not connect to gateway.",
        )
      }

      const verifiedGatewayId = client.productSession?.gatewayId?.trim() ?? ""
      if (verifiedGatewayId === "" || verifiedGatewayId === LOCAL_GATEWAY_ID) {
        try {
          void client.close()
        } catch {
          // Ignore close failure on rejected handshake.
        }
        throw new GatewayRegistryError(
          "connect-failed",
          "Gateway did not report a valid remote gatewayId.",
        )
      }

      if (registryDisposed) {
        try {
          void client.close()
        } catch {
          // Ignore close failure on teardown.
        }
        throw new GatewayRegistryError("offline", "Gateway registry was disposed.")
      }

      const existing = remotes.get(verifiedGatewayId)
      // Pairing again makes a new entry, which would hold nothing: not while
      // the cloud is still carrying out this one's wake, sleep or delete.
      if (existing && gatewayEntryHeld(existing.machine)) {
        try {
          void client.close()
        } catch {
          // Ignore close failure on a refused re-pair.
        }
        throw new GatewayRegistryError("offline", BUSY)
      }
      const cloudBox = input.cloudBox ?? existing?.record.cloudBox
      if (existing) {
        disposeRemoteEntry(existing)
      }

      credentialStore.write(verifiedGatewayId, credential)
      const record: PersistedRemoteGateway = {
        gatewayId: verifiedGatewayId,
        label,
        url,
        ...(cloudBox ? { cloudBox } : {}),
        addedAtMs: options.now(),
      }
      const mounted = createEntry(record, client)
      remotes.set(verifiedGatewayId, mounted)
      persisted = upsertRemoteGateway(persisted, record)
      options.store.write(persisted)
      notifyTopology()
      return snapshotOf(mounted)
    },

    rename(gatewayId: string, label: string): void {
      const trimmed = label.trim()
      if (trimmed === "") return
      if (gatewayId === LOCAL_GATEWAY_ID) {
        localLabel = trimmed
        notifyTopology()
        return
      }
      const entry = remotes.get(gatewayId)
      if (!entry) return
      entry.record = { ...entry.record, label: trimmed }
      entry.updatedAtMs = options.now()
      persisted = upsertRemoteGateway(persisted, entry.record)
      options.store.write(persisted)
      notifyTopology()
    },

    async remove(gatewayId: string): Promise<void> {
      if (gatewayId === LOCAL_GATEWAY_ID) {
        throw new GatewayRegistryError(
          "cannot-remove-local",
          "The local host gateway cannot be removed.",
        )
      }
      const entry = remotes.get(gatewayId)
      if (!entry) return
      return flightOf(entry, dispatch(entry, { kind: "pressRemove" }))
    },

    reconnect(gatewayId: string): void {
      if (gatewayId === LOCAL_GATEWAY_ID) return
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) return
      // G9 / M2: refused credentials, and a wake or sleep under way, refuse.
      dispatch(entry, { kind: "pressReconnect" })
    },

    updateEndpoint(gatewayId: string, nextUrl: string): void {
      const url = normalizeGatewayUrl(nextUrl)
      if (!url) return
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) return
      // A new address is a new mount, which waits like Reconnect does.
      if (gatewayEntryHeld(entry.machine) || entry.machine.phase === "refused") return
      saveUrl(entry, url)
      dispatch(entry, { kind: "pressReconnect" })
    },

    async wake(gatewayId: string): Promise<void> {
      if (gatewayId === LOCAL_GATEWAY_ID) return
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) {
        throw new GatewayRegistryError("not-found", "Unknown gateway")
      }
      // G3: a wake already under way is the one this press waits for.
      if (entry.machine.phase === "waking" && entry.flight) return entry.flight.promise
      return flightOf(entry, dispatch(entry, { kind: "pressWake" }))
    },

    ...(options.cloudBoxes
      ? (() => {
          const cloudBoxes = options.cloudBoxes
          return {
            async createCloudBox(input: CreateCloudBoxInput): Promise<GatewaySnapshot> {
              if (registryDisposed) {
                throw new GatewayRegistryError(
                  "offline",
                  "Gateway registry was disposed.",
                )
              }
              const name = input.name.trim()
              if (name === "") {
                throw new GatewayRegistryError(
                  "invalid-label",
                  "Cloud Box name is required.",
                )
              }
              // The box is named here, so every attempt below is the same
              // creation on the gateway: a lost answer, a failed audit or a
              // failed enrollment is finished by asking again, and only a box
              // that still cannot be enrolled is deleted.
              const boxId = newId()
              let lastError: unknown
              for (let attempt = 0; attempt < CLOUD_BOX_CREATE_ATTEMPTS; attempt++) {
                if (registryDisposed) break
                let created: Awaited<ReturnType<CloudBoxesLifecyclePort["create"]>>
                try {
                  created = await cloudBoxes.create({ boxId, name, cloud: input.cloud })
                } catch (error) {
                  if (isFinalCloudBoxRefusal(error)) throw error
                  lastError = error
                  continue
                }
                try {
                  return await registry.add({
                    label: created.name,
                    url: created.url,
                    credential: created.credential,
                    cloudBox: { boxId, cloud: created.cloud },
                  })
                } catch (enrollError) {
                  lastError = enrollError
                }
              }
              try {
                await cloudBoxes.delete(boxId)
              } catch {
                throw new GatewayRegistryError(
                  "offline",
                  `Cloud Box ${boxId} could not be enrolled and rollback deletion failed; remove it manually.`,
                )
              }
              throw lastError
            },

            async sleepCloudBox(gatewayId: string): Promise<void> {
              const entry = remotes.get(gatewayId)
              const boxId = entry?.record.cloudBox?.boxId
              if (!entry || entry.disposed || !boxId) {
                throw new GatewayRegistryError("not-found", "Unknown Cloud Box gateway")
              }
              return flightOf(entry, dispatch(entry, { kind: "pressSleep" }))
            },

            async deleteCloudBox(gatewayId: string): Promise<void> {
              const entry = remotes.get(gatewayId)
              const boxId = entry?.record.cloudBox?.boxId
              if (!entry || entry.disposed || !boxId) {
                throw new GatewayRegistryError("not-found", "Unknown Cloud Box gateway")
              }
              return flightOf(entry, dispatch(entry, { kind: "pressDelete" }))
            },
          }
        })()
      : {}),

    dispose(): void {
      registryDisposed = true
      for (const entry of remotes.values()) {
        disposeRemoteEntry(entry)
      }
      remotes.clear()
      listeners.clear()
      topologyListeners.clear()
    },

    entries() {
      const list: ManagedDesktopGateway[] = [localEntry()]
      for (const entry of remotes.values()) {
        list.push({
          gatewayId: entry.record.gatewayId,
          label: entry.record.label,
          status: gatewayEntryView(entry.machine).status,
          workspace: entry.mount.source,
          terminals: entry.mount.terminals,
          channels: entry.mount.channels,
        })
      }
      return list
    },

    entry(gatewayId: string) {
      if (gatewayId === LOCAL_GATEWAY_ID) return localEntry()
      const entry = remotes.get(gatewayId)
      if (!entry) return undefined
      return {
        gatewayId: entry.record.gatewayId,
        label: entry.record.label,
        status: gatewayEntryView(entry.machine).status,
        workspace: entry.mount.source,
        terminals: entry.mount.terminals,
        channels: entry.mount.channels,
      }
    },

    async remoteAttachmentApi(gatewayId) {
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed || entry.machine.phase !== "connected") {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      const client = await entry.mount.source.connected()
      if (entry.disposed || entry.machine.phase !== "connected") {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      return client.attachments
    },

    onTopologyChange(listener: () => void) {
      topologyListeners.add(listener)
      return () => {
        topologyListeners.delete(listener)
      }
    },
  }

  return registry
}
