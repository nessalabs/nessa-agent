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
 * - Uses canonical `isSignedOut` / `isAuthenticationFailure` (Gate 1 & Gate 13)
 *   and disposes `gatewaySource` immediately on `auth-refused` so retry timers
 *   halt until re-paired (G9, M3).
 * - Remounts `gatewaySource` cleanly on explicit `reconnect()` / `updateEndpoint()`
 *   / `wake()` so backoff never swallows explicit user/wake reconnects (G3, G8, M2).
 * - Calls `entry.source.dispose()` and closes sockets on `remove()`, re-pair
 *   `add()`, and `dispose()` (G11, B3).
 * - Finds a running Cloud Box that stopped answering at its address (#1427):
 *   the gateway that made it is asked where it runs now, at most once per
 *   `CLOUD_BOX_FIND_INTERVAL_MS`, and only once the connection is closed or
 *   cannot be opened (a network blip that reconnects by itself asks
 *   nothing). A sleeping box is left asleep, and a box woken
 *   `CLOUD_BOX_AUTO_WAKES` times without its gateway answering is left for
 *   the Wake button.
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
  type GatewayConnectionState,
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

/** A Cloud Box's state as the gateway that made it records it. */
export type CloudBoxRecordedState =
  "provisioning" | "running" | "sleeping" | "refused" | "deleted"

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

interface ManagedRemoteEntry {
  record: PersistedRemoteGateway
  status: GatewayConnectionState
  detail?: string
  updatedAtMs: number
  source: GatewaySource<RemoteClient>
  terminals: TerminalSource
  channels: ChannelSource
  activeClient: RemoteClient | null
  unsubState: (() => void) | null
  disposed: boolean
  wakeInFlight: Promise<void> | null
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

/**
 * How often a Cloud Box that stopped answering is looked for again: one find
 * per box in this time, however often its socket fails.
 */
export const CLOUD_BOX_FIND_INTERVAL_MS = 30_000

/**
 * How many times in a row a Cloud Box that stopped answering is woken by
 * itself before the row asks for the Wake button instead. A box whose
 * gateway never comes up would otherwise be woken forever.
 */
export const CLOUD_BOX_AUTO_WAKES = 3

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
  /** When each Cloud Box gateway was last looked for, by gateway id. */
  const lastFind = new Map<string, number>()
  /** Cloud Box gateways being put to sleep or deleted: never looked for. */
  const stopping = new Set<string>()
  /** Cloud Box gateways whose box is gone (deleted, refused, unknown): never looked for again. */
  const gone = new Set<string>()
  /**
   * Counts each sleep or delete started, by gateway id. A look that began
   * before one never wakes the box after it.
   */
  const stops = new Map<string, number>()
  /** Automatic wakes since the gateway last answered, by gateway id. */
  const autoWakes = new Map<string, number>()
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
    return {
      gatewayId: entry.record.gatewayId,
      label: entry.record.label,
      url: entry.record.url,
      isLocal: false,
      status: entry.status,
      detail: entry.detail,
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

  function disposeRemoteEntry(entry: ManagedRemoteEntry): void {
    entry.disposed = true
    entry.unsubState?.()
    entry.unsubState = null
    try {
      entry.source?.dispose()
    } catch {
      // Disposing an already-disposed source is harmless.
    }
    if (entry.activeClient) {
      try {
        void entry.activeClient.close()
      } catch {
        // Closing an already-closed socket is harmless.
      }
      entry.activeClient = null
    }
  }

  function markAuthRefused(entry: ManagedRemoteEntry, detail: string): void {
    if (entry.disposed) return
    entry.status = "auth-refused"
    entry.detail = detail
    entry.updatedAtMs = options.now()
    entry.unsubState?.()
    entry.unsubState = null
    // G9 / M3: dispose gatewaySource immediately so retry timers halt until re-paired.
    try {
      entry.source?.dispose()
    } catch {
      // Ignore already-disposed source.
    }
    if (entry.activeClient) {
      try {
        void entry.activeClient.close()
      } catch {
        // Ignore already-closed client.
      }
      entry.activeClient = null
    }
    notifyTopology()
  }

  function markIdentityRefused(
    entry: ManagedRemoteEntry,
    error: NessaGatewayIdentityError,
  ) {
    if (entry.disposed) return
    entry.status = "refused"
    entry.detail = error.message
    entry.updatedAtMs = options.now()
    notifyTopology()
  }

  /**
   * A Cloud Box gateway stopped answering at its address. A quick tunnel's
   * address changes whenever its process starts again, and a box can be
   * stopped from outside: ask the gateway that made the box. A running box
   * is woken, which starts what is down and answers where it runs now, and
   * the entry follows that address; a sleeping one stays asleep, said on
   * its row. Nothing is asked while the box is being put to sleep or
   * deleted, or more than once per `CLOUD_BOX_FIND_INTERVAL_MS`.
   */
  function findCloudBox(entry: ManagedRemoteEntry): void {
    const gatewayId = entry.record.gatewayId
    const boxId = entry.record.cloudBox?.boxId
    const cloudBoxes = options.cloudBoxes
    if (!boxId || !cloudBoxes || entry.disposed || registryDisposed) return
    if (entry.wakeInFlight || stopping.has(gatewayId) || gone.has(gatewayId)) return
    if ((autoWakes.get(gatewayId) ?? 0) >= CLOUD_BOX_AUTO_WAKES) {
      entry.detail =
        "This Cloud Box woke but its gateway did not answer. Press Wake to try again."
      entry.updatedAtMs = options.now()
      notifySnapshots()
      return
    }
    const last = lastFind.get(gatewayId)
    const now = options.now()
    if (last !== undefined && now - last < CLOUD_BOX_FIND_INTERVAL_MS) return
    lastFind.set(gatewayId, now)
    const stopsBefore = stops.get(gatewayId) ?? 0
    // The entry that asked. A Wake, reconnect or new address mounts a new
    // entry, and an answer meant for this one must not touch that one.
    const asker = entry
    /**
     * Whether an answer may still change the row: the entry that asked is
     * mounted, not connected, and not refused. A refused sign-in or identity
     * is final until re-paired; no answer may turn it back into a retry.
     */
    const answerApplies = (
      current: ManagedRemoteEntry | undefined,
    ): current is ManagedRemoteEntry =>
      current === asker &&
      !current.disposed &&
      current.status !== "connected" &&
      current.status !== "auth-refused" &&
      current.status !== "refused"
    const say = (detail: string) => {
      const current = remotes.get(gatewayId)
      if (!answerApplies(current)) return
      current.status = "disconnected"
      current.detail = detail
      current.updatedAtMs = options.now()
      notifySnapshots()
    }
    /** The box will not answer by itself: stop retrying and say why. */
    const park = (detail: string) => {
      const current = remotes.get(gatewayId)
      if (!answerApplies(current)) return
      parkEntry(current, detail)
    }
    void (async () => {
      let state: CloudBoxRecordedState | undefined
      try {
        state = await cloudBoxes.state(boxId)
      } catch (error) {
        say(
          `Could not ask where this Cloud Box runs: ${
            error instanceof Error ? error.message : "no answer"
          }`,
        )
        return
      }
      const current = remotes.get(gatewayId)
      if (!answerApplies(current)) return
      // A sleep or delete started while the cloud was asked: it decides.
      if (stopping.has(gatewayId) || (stops.get(gatewayId) ?? 0) !== stopsBefore) return
      switch (state) {
        case "running": {
          if (current.wakeInFlight) return
          autoWakes.set(gatewayId, (autoWakes.get(gatewayId) ?? 0) + 1)
          // A failed wake is said on the row by `wakeEntry`.
          await wakeEntry(current).catch(() => {})
          return
        }
        case "sleeping":
          park("Sleeping")
          return
        case "provisioning":
          // Still being made: its next failure asks again.
          return
        case "refused":
        case "deleted":
        case undefined:
          gone.add(gatewayId)
          park(
            state === "refused"
              ? "This Cloud Box was refused by its cloud."
              : "This Cloud Box no longer exists.",
          )
          return
      }
    })()
  }

  /**
   * Stop `entry` retrying: its box is asleep or gone, so its source would
   * only fail again and overwrite the row. Wake or reconnect mounts a new
   * source.
   */
  function parkEntry(entry: ManagedRemoteEntry, detail: string): void {
    entry.unsubState?.()
    entry.unsubState = null
    try {
      entry.source.dispose()
    } catch {
      // Ignore already-disposed source.
    }
    if (entry.activeClient) {
      try {
        void entry.activeClient.close()
      } catch {
        // Ignore already-closed client.
      }
      entry.activeClient = null
    }
    entry.status = "disconnected"
    entry.detail = detail
    entry.updatedAtMs = options.now()
    notifyTopology()
  }

  /** Wake `entry`'s gateway: the Wake button's path, and a found box's. */
  async function wakeEntry(entry: ManagedRemoteEntry): Promise<void> {
    const gatewayId = entry.record.gatewayId
    // G9 / R2-M2: never wake/reconnect a gateway whose credentials were refused.
    if (entry.status === "auth-refused") {
      throw new GatewayRegistryError("auth-refused", entry.detail)
    }
    const boxId = entry.record.cloudBox?.boxId
    const canWakeCloudBox = Boolean(boxId && options.cloudBoxes)
    if (!canWakeCloudBox && !options.wakeGateway) return
    // G3: single-flight wake per gatewayId.
    if (entry.wakeInFlight) return entry.wakeInFlight
    entry.status = "waking"
    entry.detail = undefined
    entry.updatedAtMs = options.now()
    notifySnapshots()
    const performWake = async (): Promise<void> => {
      if (canWakeCloudBox && boxId && options.cloudBoxes) {
        // Which gateway answers at the woken address is checked by the
        // reconnect's handshake against this entry's gatewayId.
        const woken = await options.cloudBoxes.wake(boxId)
        if (entry.disposed) return
        const normalized = normalizeGatewayUrl(woken.url)
        if (!normalized) {
          throw new GatewayRegistryError(
            "invalid-url",
            "Woken Cloud Box returned an invalid endpoint URL.",
          )
        }
        if (normalized !== entry.record.url) {
          // G8: rotate persisted endpoint URL and reconnect.
          registry.updateEndpoint?.(gatewayId, normalized)
        } else {
          registry.reconnect(gatewayId)
        }
        return
      }
      if (options.wakeGateway) {
        await options.wakeGateway(gatewayId)
        if (!entry.disposed) {
          registry.reconnect(gatewayId)
        }
      }
    }
    const flight = performWake()
      .catch((error) => {
        if (!entry.disposed) {
          entry.status = "refused"
          entry.detail = error instanceof Error ? error.message : "Could not wake gateway"
          entry.updatedAtMs = options.now()
          notifySnapshots()
        }
        throw error
      })
      .finally(() => {
        entry.wakeInFlight = null
      })
    entry.wakeInFlight = flight
    return flight
  }

  function mountRemote(
    record: PersistedRemoteGateway,
    preconnected?: RemoteClient,
  ): ManagedRemoteEntry {
    let initialClient: RemoteClient | null = preconnected ?? null
    const hasCredential = credentialStore.read(record.gatewayId) !== null

    const entry: ManagedRemoteEntry = {
      record,
      status: preconnected ? "connected" : hasCredential ? "connecting" : "auth-refused",
      detail:
        !preconnected && !hasCredential
          ? "Re-pair this gateway to reconnect."
          : undefined,
      updatedAtMs: options.now(),
      source: undefined as unknown as GatewaySource<RemoteClient>,
      terminals: undefined as unknown as TerminalSource,
      channels: undefined as unknown as ChannelSource,
      activeClient: preconnected ?? null,
      unsubState: null,
      disposed: false,
      wakeInFlight: null,
    }

    const bindClientState = (client: RemoteClient) => {
      entry.unsubState?.()
      entry.activeClient = client
      if (client.onConnectionStateChange) {
        entry.unsubState = client.onConnectionStateChange((state) => {
          if (entry.disposed) return
          if (state.status === "connected") {
            const wasConnected = entry.status === "connected"
            autoWakes.delete(entry.record.gatewayId)
            entry.status = "connected"
            entry.detail = undefined
            entry.updatedAtMs = options.now()
            if (!wasConnected) notifyTopology()
            else notifySnapshots()
          } else if (state.status === "reconnecting") {
            if (entry.status !== "auth-refused") {
              entry.status = "reconnecting"
              entry.updatedAtMs = options.now()
              notifySnapshots()
            }
          } else if (state.status === "closed") {
            if (isAuthError(state.error)) {
              markAuthRefused(entry, "Credentials were rejected — re-pair this gateway.")
            } else if (state.error instanceof NessaGatewayIdentityError) {
              markIdentityRefused(entry, state.error)
            } else if (entry.status !== "auth-refused") {
              entry.status = "disconnected"
              entry.updatedAtMs = options.now()
              notifySnapshots()
              findCloudBox(entry)
            }
          }
        })
      }
    }

    if (preconnected) {
      bindClientState(preconnected)
    }

    const connect = async (): Promise<RemoteClient> => {
      if (entry.disposed) {
        throw new GatewayRegistryError("offline", "Gateway was removed")
      }
      if (entry.status === "auth-refused") {
        throw new GatewayRegistryError("auth-refused", entry.detail)
      }
      if (initialClient) {
        const reused = initialClient
        initialClient = null
        return reused
      }
      const credential = credentialStore.read(entry.record.gatewayId)
      if (!credential) {
        markAuthRefused(entry, "Re-pair this gateway to reconnect.")
        throw new GatewayRegistryError("auth-refused", entry.detail)
      }
      entry.status = entry.activeClient ? "reconnecting" : "connecting"
      entry.updatedAtMs = options.now()
      notifySnapshots()
      try {
        const client = await connectRemote({
          url: entry.record.url,
          credential,
        })
        if (entry.disposed) {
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
          throw new NessaGatewayIdentityError()
        }
        bindClientState(client)
        autoWakes.delete(entry.record.gatewayId)
        entry.status = "connected"
        entry.detail = undefined
        entry.updatedAtMs = options.now()
        notifyTopology()
        return client
      } catch (error) {
        if (error instanceof NessaGatewayIdentityError) {
          markIdentityRefused(entry, error)
          throw new GatewayRegistryError("connect-failed", error.message)
        }
        if (isAuthError(error)) {
          markAuthRefused(entry, "Credentials were rejected — re-pair this gateway.")
          throw error
        }
        if (!entry.disposed) {
          entry.status = "disconnected"
          entry.detail =
            error instanceof Error ? error.message : "Could not reach gateway"
          entry.updatedAtMs = options.now()
          notifySnapshots()
          findCloudBox(entry)
        }
        throw error
      }
    }

    const source = gatewaySource({
      connect,
      clock: { now: options.now, after: options.after },
      imageBytes: options.imageBytes,
    })
    entry.source = source
    entry.terminals = terminalGateway({
      connected: source.connected,
      followClient: source.followClient,
      newId,
    })
    entry.channels = channelGateway({
      connected: () => source.connected() as unknown as Promise<NessaClientType>,
    })
    if (entry.status === "auth-refused") {
      // R2-M1: halt retry timers immediately when restored without a credential.
      source.dispose()
    }
    return entry
  }

  for (const record of persisted) {
    remotes.set(record.gatewayId, mountRemote(record))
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
      const mounted = mountRemote(record, client)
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
      disposeRemoteEntry(entry)
      remotes.delete(gatewayId)
      lastFind.delete(gatewayId)
      gone.delete(gatewayId)
      stops.delete(gatewayId)
      autoWakes.delete(gatewayId)
      credentialStore.remove(gatewayId)
      persisted = removeRemoteGateway(persisted, gatewayId)
      options.store.write(persisted)
      notifyTopology()
    },

    reconnect(gatewayId: string): void {
      if (gatewayId === LOCAL_GATEWAY_ID) return
      const existing = remotes.get(gatewayId)
      if (!existing || existing.disposed) return
      // G9 / M2: never reconnect silently when credentials were refused.
      if (existing.status === "auth-refused") return
      const record = existing.record
      disposeRemoteEntry(existing)
      const remounted = mountRemote(record)
      remounted.status = "reconnecting"
      remounted.updatedAtMs = options.now()
      remotes.set(gatewayId, remounted)
      notifyTopology()
      void remounted.source.connected().catch(() => {
        // Error state is recorded by `connect()`.
      })
    },

    updateEndpoint(gatewayId: string, nextUrl: string): void {
      const url = normalizeGatewayUrl(nextUrl)
      if (!url) return
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) return
      entry.record = { ...entry.record, url }
      persisted = upsertRemoteGateway(persisted, entry.record)
      options.store.write(persisted)
      registry.reconnect(gatewayId)
    },

    async wake(gatewayId: string): Promise<void> {
      if (gatewayId === LOCAL_GATEWAY_ID) return
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) {
        throw new GatewayRegistryError("not-found", "Unknown gateway")
      }
      // Pressed by a person: the box may be woken by itself again.
      autoWakes.delete(gatewayId)
      gone.delete(gatewayId)
      return wakeEntry(entry)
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
              if (entry.wakeInFlight) {
                throw new GatewayRegistryError(
                  "offline",
                  "Cloud Box is currently waking; wait before sleeping.",
                )
              }
              stopping.add(gatewayId)
              stops.set(gatewayId, (stops.get(gatewayId) ?? 0) + 1)
              try {
                await cloudBoxes.sleep(boxId)
              } finally {
                stopping.delete(gatewayId)
              }
              if (registryDisposed) return
              const current = remotes.get(gatewayId)
              if (!current || current !== entry || current.disposed) {
                return
              }
              parkEntry(current, "Sleeping")
            },

            async deleteCloudBox(gatewayId: string): Promise<void> {
              const entry = remotes.get(gatewayId)
              const boxId = entry?.record.cloudBox?.boxId
              if (!entry || entry.disposed || !boxId) {
                throw new GatewayRegistryError("not-found", "Unknown Cloud Box gateway")
              }
              stopping.add(gatewayId)
              stops.set(gatewayId, (stops.get(gatewayId) ?? 0) + 1)
              try {
                await cloudBoxes.delete(boxId)
              } catch (error) {
                stopping.delete(gatewayId)
                throw error
              }
              if (registryDisposed) {
                credentialStore.remove(gatewayId)
                persisted = removeRemoteGateway(persisted, gatewayId)
                options.store.write(persisted)
                return
              }
              await registry.remove(gatewayId)
              stopping.delete(gatewayId)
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
          status: entry.status,
          workspace: entry.source,
          terminals: entry.terminals,
          channels: entry.channels,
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
        status: entry.status,
        workspace: entry.source,
        terminals: entry.terminals,
        channels: entry.channels,
      }
    },

    async remoteAttachmentApi(gatewayId) {
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed || entry.status !== "connected") {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      const client = await entry.source.connected()
      if (entry.disposed || entry.status !== "connected") {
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
