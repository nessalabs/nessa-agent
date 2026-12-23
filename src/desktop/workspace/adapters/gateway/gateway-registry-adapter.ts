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
import { CloudBoxRefused, namingRefusals } from "./cloud-box-refused"
import { hostedTokensOf } from "./hosted-credential"
import {
  CallFailed,
  refusalCode,
  NessaClient,
  NessaGatewayIdentityError,
  type ArtifactChanged,
  type ClientFiles,
  type ConnectionState,
  type NessaClient as NessaClientType,
} from "@nessa/client/internal"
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
  type CloudKind,
  type GatewayRegistryPort,
  type SshGatewayInput,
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

import {
  cloudBoxRefusalIsFinal,
  cloudBoxRefusalWords,
  type CloudBox,
  type CloudBoxListing,
} from "../../model/cloud-box"

export {
  CLOUD_BOX_AUTO_WAKES,
  CLOUD_BOX_FIND_INTERVAL_MS,
  type CloudBoxRecordedState,
} from "../../model/gateway-entry"

export type RemoteClient = GatewayClient &
  TerminalClient & {
    readonly calls: {
      readonly window: Pick<NessaClientType["calls"]["window"], "openPreview">
    }
    readonly files: ClientFiles
    readonly productSession?: { readonly gatewayId: string }
    readonly connectionState?: ConnectionState
    onConnectionStateChange?(listener: (state: ConnectionState) => void): () => void
    close(): void | Promise<void>
  }

/** The returned client's recovered transports must keep its authenticated gateway ID. */
export type RemoteClientConnector = (params: {
  readonly url: string
  readonly credential: string
  /**
   * Keep a credential the connection renewed (a hosted organization
   * gateway's refreshed sign-in), or `null` when its sign-in ended.
   */
  readonly saveCredential?: (credential: string | null) => void
  /** The credential as it is saved now (a hosted sign-in reads it each time it takes its tokens). */
  readonly loadCredential?: () => string | undefined
}) => Promise<RemoteClient>

export interface FoundCloudBox {
  readonly boxId: string
  readonly name: string
  readonly cloud: CloudKind
  readonly url: string
  readonly credential: string
}

/** Process-boundary port for persistent Cloud Box VM lifecycle orchestration (#1420). */
export interface CloudBoxesLifecyclePort {
  /**
   * The person's box of `cloud`, as the Mac's gateway holds it: the one it
   * already has, resumed, or a new one when it has none (`cloud.boxes.ensure`).
   * Asked again, it is the same box. Rejects with an error whose `refusal`
   * names a gateway refusal code, or none for a transport failure or a timeout.
   */
  ensure(cloud: CloudKind): Promise<FoundCloudBox>
  tryAgain(box: CloudBox): Promise<FoundCloudBox>
  list(): Promise<CloudBoxListing>
  takeOffTheList(boxId: string): Promise<void>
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
    /** The local gateway's own identity, from its handshake. */
    readonly identity?: () => Promise<string | undefined>
  }
  readonly store: RemoteGatewayStore
  /** Process-boundary credential store seam (defaults to in-memory, never localStorage). */
  readonly credentialStore?: RemoteGatewayCredentialStore
  readonly now: () => number
  readonly after: (ms: number, run: () => void) => () => void
  readonly newId?: () => string
  /** Attachment byte reader + digest for remote conversations (Codex P2). */
  readonly imageBytes?: ImageBytes
  readonly onArtifactChanged?: (gatewayId: string, change: ArtifactChanged) => void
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
  /** Set once its answer, or its deadline, was taken: later news is dropped. */
  done: boolean
}

interface ManagedRemoteEntry {
  record: PersistedRemoteGateway
  machine: GatewayEntryState
  updatedAtMs: number
  mount: Mount
  disposed: boolean
  flight: Flight | null
}

function defaultConnectRemote(now: () => number): RemoteClientConnector {
  return (params) => {
    const options = {
      url: params.url,
      pinGatewayIdentity: true,
      role: "surface",
      surface: { kind: "desktop", instance: crypto.randomUUID() },
      client: { id: "nessa-desktop-remote", version: "0.1.0", platform: "browser" },
    } as const
    if (hostedTokensOf(params.credential))
      return import("./hosted-connect").then(
        ({ connectHosted }) =>
          connectHosted(options, {
            now,
            load: params.loadCredential ?? (() => params.credential),
            save: (credential) => params.saveCredential?.(credential),
          }) as unknown as Promise<RemoteClient>,
      )
    return NessaClient.connect({
      ...options,
      auth: { credential: params.credential },
    }) as unknown as Promise<RemoteClient>
  }
}

/** How many times `ensureCloudBox` asks for the person's box before giving up. */
export const CLOUD_BOX_ENSURE_ATTEMPTS = 3
/**
 * How long a wake, sleep or delete may hold its entry. One with no answer
 * by then is taken as failed: the box may or may not have changed, which a
 * failed answer already allows, and the entry is offered again.
 */
export const CLOUD_BOX_ANSWER_TIMEOUT_MS = 300_000
/** How long a lookup may stay out before it counts as failed. */
export const CLOUD_BOX_LOOKUP_TIMEOUT_MS = 60_000

function isAuthError(error: unknown): boolean {
  return isSignedOut(error)
}

function messageOf(error: unknown, fallback: string): string {
  return error instanceof Error && error.message !== "" ? error.message : fallback
}

const cloudCallFailed = (error: unknown): boolean =>
  refusalCode(error) !== undefined || error instanceof CallFailed

function callWords(error: unknown, fallback: string): string {
  return cloudCallFailed(error) && !(error instanceof CloudBoxRefused)
    ? fallback
    : messageOf(error, fallback)
}

function failureWords(error: unknown, kind: "wake" | "sleep" | "delete"): string {
  return cloudBoxRefusalWords(error) ?? callWords(error, FAILED[kind])
}

const CREDENTIALS_REJECTED = "Credentials were rejected — re-pair this gateway."
const REPAIR_TO_RECONNECT = "Re-pair this gateway to reconnect."
const NO_ANSWER = "The cloud did not answer in time. Try again."
const NOT_A_BOX = "Unknown Cloud Box gateway"
const FAILED = {
  wake: "Could not wake gateway",
  sleep: "Could not sleep",
  delete: "Could not delete",
} as const

function failed(kind: "wake" | "sleep" | "delete", detail: string): GatewayEntryEvent {
  switch (kind) {
    case "wake":
      return { kind: "wakeFailed", detail }
    case "sleep":
      return { kind: "sleepFailed", detail }
    case "delete":
      return { kind: "deleteFailed", detail }
  }
}

const BUSY =
  "This gateway is waking, going to sleep or being deleted; wait until it finishes."

export type ManagedDesktopGateway = ManagedWorkspaceGateway &
  ManagedTerminalGateway &
  ManagedChannelGateway

export interface DesktopGatewayRegistry extends GatewayRegistryPort {
  syncSshHosts(hosts: readonly SshGatewayInput[]): void
  entries(): readonly ManagedDesktopGateway[]
  entry(gatewayId: string): ManagedDesktopGateway | undefined
  remoteFiles(gatewayId: string): Promise<ClientFiles>
  /** The connected client of a remote gateway, for the vertical that calls it directly (Issues). */
  remoteClient(gatewayId: string): Promise<object>
  /** The remote gateways the window signed in to as an organization (a hosted sign-in is their credential). */
  organizations(): readonly GatewaySnapshot[]
  followSource(
    gatewayId: string,
    attach: (source: GatewaySource<RemoteClient>) => () => void,
  ): () => void
  onTopologyChange(listener: () => void): () => void
  localIdentity(): Promise<string | undefined>
}

/**
 * Create the Desktop's multi-gateway registry.
 */
export function createGatewayRegistry(
  options: GatewayRegistryOptions,
): DesktopGatewayRegistry {
  const cloudBoxes = options.cloudBoxes && namingRefusals(options.cloudBoxes)
  const connectRemote = options.connectRemote ?? defaultConnectRemote(options.now)
  const credentialStore = options.credentialStore ?? inMemoryGatewayCredentialStore()
  const newId = options.newId ?? (() => crypto.randomUUID())
  const listeners = new Set<(gateways: readonly GatewaySnapshot[]) => void>()
  const topologyListeners = new Set<() => void>()
  const remotes = new Map<string, ManagedRemoteEntry>()
  let registryDisposed = false
  let localLabel = options.local.label
  let persisted: readonly PersistedRemoteGateway[] = options.store.read()
  const sshCredentials = new Map<string, string>()

  function saveRecords(): void {
    options.store.write(persisted.filter((record) => !record.sshHost))
  }

  function credentialOf(gatewayId: string): string | null {
    return sshCredentials.get(gatewayId) ?? credentialStore.read(gatewayId)
  }

  /**
   * `entry`'s saved credential, read and written only while `entry` is still
   * the one the registry holds for its gateway. Once it is removed or
   * replaced, a read finds nothing and a write lands nowhere, so a retired
   * connection can neither spend nor overwrite its replacement's tokens. An
   * SSH host's credential is the app's, which the window never saves.
   */
  function credentialSlotOf(entry: ManagedRemoteEntry):
    | {
        load: () => string | undefined
        save: (next: string | null) => void
      }
    | undefined {
    const gatewayId = entry.record.gatewayId
    if (sshCredentials.has(gatewayId)) return undefined
    return {
      load: () =>
        live(entry) ? (credentialStore.read(gatewayId) ?? undefined) : undefined,
      save: (next) => {
        if (!live(entry)) return
        if (next === null) credentialStore.remove(gatewayId)
        else credentialStore.write(gatewayId, next)
      },
    }
  }

  const localEntry = (): ManagedDesktopGateway => ({
    gatewayId: LOCAL_GATEWAY_ID,
    label: localLabel,
    status: "connected",
    workspace: options.local.workspace,
    terminals: options.local.terminals,
    channels: options.local.channels,
  })

  const managed = (entry: ManagedRemoteEntry): ManagedDesktopGateway => ({
    gatewayId: entry.record.gatewayId,
    label: entry.record.label,
    status: gatewayEntryView(entry.machine).status,
    workspace: entry.mount.source,
    terminals: entry.mount.terminals,
    channels: entry.mount.channels,
    ...(entry.record.cloudBox ? { boxId: entry.record.cloudBox.boxId } : {}),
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
      ...(entry.record.sshHost ? { sshHost: entry.record.sshHost } : {}),
      ...(entry.record.isOrganization ? { isOrganization: true } : {}),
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
    const canFind = Boolean(entry.record.cloudBox?.boxId && cloudBoxes)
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
      case "sleep":
      case "delete":
        fly(entry, effect.kind)
        return
      case "remove":
        forget(entry)
        return
    }
  }

  /**
   * Start the wake, sleep or delete the entry is now held for. Exactly one
   * answer reaches the reducer: the cloud's, or a failure at the deadline.
   * Whichever comes second is dropped, so a late answer can never land in a
   * later hold of the same kind.
   */
  function fly(entry: ManagedRemoteEntry, kind: "wake" | "sleep" | "delete"): void {
    let settle!: (error?: unknown) => void
    const promise = new Promise<void>((resolve, reject) => {
      settle = (error) => (error === undefined ? resolve() : reject(error))
    })
    // An auto-wake has nobody waiting; its failure is on the row.
    promise.catch(() => {})
    const flight: Flight = { promise, done: false }
    entry.flight = flight
    let stopDeadline = () => {}
    const finish = (event: GatewayEntryEvent | null, error?: unknown) => {
      if (flight.done) return
      flight.done = true
      stopDeadline()
      if (entry.flight === flight) entry.flight = null
      if (event && live(entry)) dispatch(entry, event)
      settle(error)
    }
    stopDeadline = options.after(CLOUD_BOX_ANSWER_TIMEOUT_MS, () => {
      const error = new GatewayRegistryError("offline", NO_ANSWER)
      finish(failed(kind, NO_ANSWER), error)
    })
    const ours = () => !flight.done && live(entry)
    void perform(entry, kind, ours).then(
      (event) => finish(event),
      (error: unknown) => {
        const words = failureWords(error, kind)
        finish(
          failed(kind, words),
          cloudCallFailed(error)
            ? new GatewayRegistryError("said-on-row", words, { cause: error })
            : error,
        )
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

  /**
   * Ask the gateway that made the box where it is. One answer reaches the
   * reducer: the cloud's, or a failure at the deadline, so a lookup that
   * hangs cannot stop the entry from asking again.
   */
  function lookup(entry: ManagedRemoteEntry, ticket: number): void {
    const boxId = entry.record.cloudBox?.boxId
    if (!boxId || !cloudBoxes) return
    let done = false
    let stopDeadline = () => {}
    const finish = (event: GatewayEntryEvent) => {
      if (done) return
      done = true
      stopDeadline()
      if (live(entry)) dispatch(entry, event)
    }
    const failedWith = (why: string): GatewayEntryEvent => ({
      kind: "lookupFailed",
      ticket,
      detail: `Could not ask where this Cloud Box runs: ${why}`,
    })
    stopDeadline = options.after(CLOUD_BOX_LOOKUP_TIMEOUT_MS, () =>
      finish(failedWith("no answer in time")),
    )
    void cloudBoxes.state(boxId).then(
      (state) => finish({ kind: "lookupAnswered", ticket, state }),
      (error: unknown) => finish(failedWith(callWords(error, "no answer"))),
    )
  }

  /**
   * Carry out a wake, sleep or delete, and name the event its success is.
   * `ours` says whether this flight still speaks for the entry.
   */
  async function perform(
    entry: ManagedRemoteEntry,
    kind: "wake" | "sleep" | "delete",
    ours: () => boolean,
  ): Promise<GatewayEntryEvent | null> {
    const gatewayId = entry.record.gatewayId
    const boxId = entry.record.cloudBox?.boxId
    switch (kind) {
      case "wake":
        if (boxId && cloudBoxes) {
          // Which gateway answers at the woken address is checked by the new
          // mount's handshake against this entry's gatewayId.
          const woken = await cloudBoxes.wake(boxId)
          const url = normalizeGatewayUrl(woken.url)
          if (!url) {
            throw new GatewayRegistryError(
              "invalid-url",
              "Woken Cloud Box returned an invalid endpoint URL.",
            )
          }
          if (ours() && url !== entry.record.url) saveUrl(entry, url)
        } else if (options.wakeGateway) {
          await options.wakeGateway(gatewayId)
        }
        return { kind: "wakeAnswered" }
      case "sleep":
        if (!boxId || !cloudBoxes) throw new GatewayRegistryError("not-found", NOT_A_BOX)
        await cloudBoxes.sleep(boxId)
        return { kind: "sleepAnswered" }
      case "delete":
        if (!boxId || !cloudBoxes) throw new GatewayRegistryError("not-found", NOT_A_BOX)
        await cloudBoxes.delete(boxId)
        if (registryDisposed) {
          // The registry is gone, but the box is: forget its record anyway.
          credentialStore.remove(gatewayId)
          persisted = removeRemoteGateway(persisted, gatewayId)
          saveRecords()
          return null
        }
        return { kind: "deleteAnswered" }
    }
  }

  function saveUrl(entry: ManagedRemoteEntry, url: string): void {
    entry.record = { ...entry.record, url }
    persisted = upsertRemoteGateway(persisted, entry.record)
    saveRecords()
  }

  /** Dispose `entry` and forget it, its credential and its record. */
  function forget(entry: ManagedRemoteEntry): void {
    const gatewayId = entry.record.gatewayId
    disposeRemoteEntry(entry)
    if (remotes.get(gatewayId) === entry) remotes.delete(gatewayId)
    sshCredentials.delete(gatewayId)
    credentialStore.remove(gatewayId)
    persisted = removeRemoteGateway(persisted, gatewayId)
    saveRecords()
    notifyTopology()
  }

  function createEntry(
    record: PersistedRemoteGateway,
    preconnected?: RemoteClient,
  ): ManagedRemoteEntry {
    const hasCredential = credentialOf(record.gatewayId) !== null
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
      const credential = credentialOf(entry.record.gatewayId)
      if (!credential) {
        say({ kind: "authRefused", mount: version, detail: REPAIR_TO_RECONNECT })
        throw new GatewayRegistryError("auth-refused", REPAIR_TO_RECONNECT)
      }
      let client: RemoteClient
      try {
        const slot = credentialSlotOf(entry)
        client = await connectRemote({
          url: entry.record.url,
          credential,
          ...(slot && { saveCredential: slot.save, loadCredential: slot.load }),
        })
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
      onArtifactChanged: (change) =>
        options.onArtifactChanged?.(entry.record.gatewayId, change),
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
        connected: async () =>
          ((await source.connected()) as unknown as NessaClientType).calls,
        agents: () => source.agents(),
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

    organizations: () =>
      listSnapshots().filter((snapshot) => {
        if (snapshot.isLocal) return false
        if (snapshot.isOrganization === true) return true
        const credential = credentialOf(snapshot.gatewayId)
        return credential !== null && hostedTokensOf(credential) !== undefined
      }),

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
      let credential = input.credential.trim()
      let owner: ManagedRemoteEntry | null = null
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
        client = await connectRemote({
          url,
          credential,
          loadCredential: () => {
            if (owner === null) return credential
            const slot = credentialSlotOf(owner)
            return slot
              ? slot.load()
              : (credentialOf(owner.record.gatewayId) ?? undefined)
          },
          saveCredential: (next) => {
            if (owner === null) {
              if (next !== null) credential = next
              return
            }
            credentialSlotOf(owner)?.save(next)
          },
        })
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

      if (input.wanted && !input.wanted()) {
        void Promise.resolve()
          .then(() => client.close())
          .catch(() => undefined)
        throw new GatewayRegistryError("cancelled", "Adding the gateway was cancelled.")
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
      const isOrganization =
        hostedTokensOf(credential) !== undefined ||
        hostedTokensOf(input.credential.trim()) !== undefined ||
        existing?.record.isOrganization === true
      if (existing) {
        disposeRemoteEntry(existing)
      }

      credentialStore.write(verifiedGatewayId, credential)
      const record: PersistedRemoteGateway = {
        gatewayId: verifiedGatewayId,
        label,
        url,
        ...(cloudBox ? { cloudBox } : {}),
        ...(isOrganization ? { isOrganization: true } : {}),
        addedAtMs: options.now(),
      }
      const mounted = createEntry(record, client)
      owner = mounted
      remotes.set(verifiedGatewayId, mounted)
      persisted = upsertRemoteGateway(persisted, record)
      saveRecords()
      notifyTopology()
      return snapshotOf(mounted)
    },

    syncSshHosts(hosts: readonly SshGatewayInput[]): void {
      if (registryDisposed) return
      let changed = false
      const wanted = new Set(hosts.map((host) => host.gatewayId))
      for (const entry of Array.from(remotes.values())) {
        if (entry.record.sshHost && !wanted.has(entry.record.gatewayId)) {
          sshCredentials.delete(entry.record.gatewayId)
          forget(entry)
        }
      }
      for (const host of hosts) {
        const url = normalizeGatewayUrl(host.url)
        if (url === null || host.credential === "") continue
        const sshHost = { alias: host.alias, registrationId: host.registrationId }
        const existing = remotes.get(host.gatewayId)
        if (
          existing?.record.sshHost &&
          existing.record.url === url &&
          sshCredentials.get(host.gatewayId) === host.credential
        ) {
          if (
            existing.record.label !== host.alias ||
            existing.record.sshHost.registrationId !== host.registrationId
          ) {
            existing.record = { ...existing.record, label: host.alias, sshHost }
            changed = true
          }
          continue
        }
        if (existing && gatewayEntryHeld(existing.machine)) continue
        if (existing) {
          disposeRemoteEntry(existing)
          if (!existing.record.sshHost) {
            credentialStore.remove(host.gatewayId)
            persisted = removeRemoteGateway(persisted, host.gatewayId)
          }
        }
        sshCredentials.set(host.gatewayId, host.credential)
        const record: PersistedRemoteGateway = {
          gatewayId: host.gatewayId,
          label: host.alias,
          url,
          sshHost,
          addedAtMs: existing?.record.addedAtMs ?? options.now(),
        }
        remotes.set(host.gatewayId, createEntry(record))
        persisted = upsertRemoteGateway(persisted, record)
        changed = true
      }
      if (changed) {
        saveRecords()
        notifyTopology()
      }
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
      saveRecords()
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
      if (gatewayEntryHeld(entry.machine)) {
        throw new GatewayRegistryError("offline", BUSY)
      }
      // Saved even on refused credentials, which only pairing again ends.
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

    ...(cloudBoxes
      ? (() => {
          const lifecycle = cloudBoxes
          // One enrollment per cloud: a second project switching while the
          // first is still finding the box waits for that one, as a second
          // Wake press does. Two would each add the box, and the second add
          // replaces the first's connection under whatever runs on it.
          const enrolling = new Map<CloudKind, Promise<GatewaySnapshot>>()
          const ensureCloudBox = (cloud: CloudKind): Promise<GatewaySnapshot> => {
            const flying = enrolling.get(cloud)
            return flying ?? enrollment(cloud, () => enroll(cloud))
          }
          function enrollment(
            cloud: CloudKind,
            run: () => Promise<GatewaySnapshot>,
          ): Promise<GatewaySnapshot> {
            const before = enrolling.get(cloud)
            const flight = (before ? before.then(run, run) : run()).finally(() => {
              if (enrolling.get(cloud) === flight) enrolling.delete(cloud)
            })
            enrolling.set(cloud, flight)
            return flight
          }
          const works = (entry: ManagedRemoteEntry) =>
            live(entry) &&
            entry.machine.phase !== "gone" &&
            gatewayEntryView(entry.machine).status !== "auth-refused"
          const added = async (found: FoundCloudBox) => {
            const snapshot = await registry.add({
              label: found.name,
              url: found.url,
              credential: found.credential,
              cloudBox: { boxId: found.boxId, cloud: found.cloud },
            })
            for (const entry of [...remotes.values()])
              if (
                entry.record.cloudBox?.boxId === found.boxId &&
                entry.record.gatewayId !== snapshot.gatewayId &&
                !gatewayEntryHeld(entry.machine)
              )
                forget(entry)
            return snapshot
          }
          async function enroll(cloud: CloudKind): Promise<GatewaySnapshot> {
            if (registryDisposed) {
              throw new GatewayRegistryError("offline", "Gateway registry was disposed.")
            }
            // An entry the window already has is the box: enrolling it
            // again would replace its connection and cut what works there.
            const held = [...remotes.values()].find(
              (entry) => entry.record.cloudBox?.cloud === cloud && works(entry),
            )
            if (held) return snapshotOf(held)
            // Nothing here deletes a box: it is the person's, and other
            // projects may run on it. A failure is finished by asking again.
            let lastError: unknown
            for (let attempt = 0; attempt < CLOUD_BOX_ENSURE_ATTEMPTS; attempt++) {
              if (registryDisposed) break
              let found: FoundCloudBox
              try {
                found = await lifecycle.ensure(cloud)
              } catch (error) {
                if (cloudBoxRefusalIsFinal(error)) throw error
                lastError = error
                continue
              }
              try {
                return await added(found)
              } catch (enrollError) {
                lastError = enrollError
              }
            }
            throw lastError
          }
          return {
            ensureCloudBox,

            cloudBoxes: {
              list: () => cloudBoxes.list(),
              tryAgain: async (box: CloudBox) => {
                await enrollment(box.cloud, async () => {
                  const held = [...remotes.values()].find(
                    (entry) =>
                      entry.record.cloudBox?.boxId === box.boxId &&
                      gatewayEntryView(entry.machine).status === "connected",
                  )
                  return held ? snapshotOf(held) : added(await cloudBoxes.tryAgain(box))
                })
              },
              delete: (boxId: string) => cloudBoxes.delete(boxId),
              takeOffTheList: (boxId: string) => cloudBoxes.takeOffTheList(boxId),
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

    localIdentity: () => options.local.identity?.() ?? Promise.resolve(undefined),

    entries() {
      const list: ManagedDesktopGateway[] = [localEntry()]
      for (const entry of remotes.values()) list.push(managed(entry))
      return list
    },

    entry(gatewayId: string) {
      if (gatewayId === LOCAL_GATEWAY_ID) return localEntry()
      const entry = remotes.get(gatewayId)
      return entry ? managed(entry) : undefined
    },

    async openPreview(gatewayId, conversationId, port) {
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) throw new GatewayRegistryError("offline")
      const mount = entry.mount
      const endpoint = entry.record.url
      const client = await mount.source.connected()
      if (entry.mount !== mount || entry.disposed)
        throw new GatewayRegistryError("offline")
      const { ticket } = (await client.calls.window.openPreview({
        conversationId,
        port,
      })) as { ticket: string }
      if (entry.mount !== mount || entry.disposed || entry.record.url !== endpoint)
        throw new GatewayRegistryError("offline")
      return { endpoint, ticket }
    },
    async remoteFiles(gatewayId) {
      const entry = remotes.get(gatewayId)
      const serving = (it: ManagedRemoteEntry) =>
        !it.disposed && gatewayEntryView(it.machine).status === "connected"
      if (!entry || !serving(entry)) {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      const client = await entry.mount.source.connected()
      if (!serving(entry)) {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      return client.files
    },

    async remoteClient(gatewayId) {
      const entry = remotes.get(gatewayId)
      if (!entry || entry.disposed) {
        throw new GatewayRegistryError("offline", "Gateway is unavailable")
      }
      return entry.mount.source.connected()
    },

    followSource(gatewayId, attach) {
      let held: GatewaySource<RemoteClient> | undefined
      let detach: () => void = () => undefined
      const follow = () => {
        const next = remotes.get(gatewayId)?.mount.source
        if (next === held) return
        detach()
        held = next
        detach = next ? attach(next) : () => undefined
      }
      follow()
      topologyListeners.add(follow)
      return () => {
        topologyListeners.delete(follow)
        detach()
      }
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
