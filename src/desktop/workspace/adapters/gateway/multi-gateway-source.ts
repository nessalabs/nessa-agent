/**
 * Composite `WorkspaceSource` across 1..N gateways (ADR 1417, #1419).
 *
 * Qualifies every remote gateway's section, channel, session, and coordinator
 * IDs with `(gatewayId, rawId)` at this adapter boundary (G10), isolates
 * failures so an offline gateway never disturbs live gateways (G1), and routes
 * every mutation strictly to its owning gateway without cross-gateway fallback
 * (G2, G9).
 */
import type { ChatFate } from "../../model/session-lifecycle"
import {
  inItsProject,
  joinChats,
  listedAs,
  listedNow,
  listedPlaces,
  type ChatPlace,
} from "../../model/chat-place"
import { forgotten, remembered, removedAt, type Removal } from "../../model/retention"
import { joinProjects, type JoinContext } from "../../model/project-join"
import {
  LOCAL_GATEWAY_ID,
  parseQualifiedId,
  qualifyEntityId,
  readsFrom,
  type GatewayConnectionState,
} from "../../model/gateway-id"
import type { AccessMode } from "../../model/access"
import type { ModelReceipt, ModelSelection, ModelAttempt } from "../../model/model-choice"
import type { QuestionChoice, Transcript } from "../../model/transcript"
import type {
  Channel,
  Section,
  SessionSummary,
  WorkspaceIndex,
} from "../../model/workspace-index"
import {
  WorkspaceSourceError,
  type ApprovalScope,
  type ChatPlaces,
  type Initiator,
  type OutgoingMessage,
  type WorkspaceSource,
  type WorkspaceUpdate,
} from "../../application/ports"

export interface ManagedWorkspaceGateway {
  readonly gatewayId: string
  readonly label: string
  readonly status: GatewayConnectionState
  readonly workspace: WorkspaceSource
  /** The Cloud Box this gateway runs on, when it is one. */
  readonly boxId?: string
  /**
   * `false` for a gateway the window reaches only for chats shared with the
   * person: routed to, never listed in the index.
   */
  readonly listed?: false
}

export interface MultiGatewayWorkspaceBacking {
  /** Current gateways in display order (local first, then remotes). */
  entries(): readonly ManagedWorkspaceGateway[]
  /** Lookup one gateway by `gatewayId`. */
  entry(gatewayId: string): ManagedWorkspaceGateway | undefined
  /** Notified whenever the set of gateways, labels, or connection states changes. */
  onTopologyChange(listener: () => void): () => void
  /** The Mac gateway's own identity, once its handshake said it. */
  localIdentity?(): Promise<string | undefined>
  /** Wakes a sleeping Cloud Box gateway; resolves once it answers. */
  wake?(gatewayId: string): Promise<void>
}

function boxGatewaysOf(
  backing: MultiGatewayWorkspaceBacking,
): ReadonlyMap<string, string> {
  const boxGateways = new Map<string, string>()
  for (const entry of backing.entries())
    if (entry.boxId !== undefined) boxGateways.set(entry.boxId, entry.gatewayId)
  return boxGateways
}

async function joinContext(backing: MultiGatewayWorkspaceBacking): Promise<JoinContext> {
  const boxGateways = boxGatewaysOf(backing)
  const localIdentity = await backing.localIdentity?.().catch(() => undefined)
  return { localIdentity, boxGateways }
}

function qualifySection(
  gateway: ManagedWorkspaceGateway,
  section: Section,
  multi: boolean,
): Section {
  if (gateway.gatewayId === LOCAL_GATEWAY_ID) {
    return {
      ...section,
      name: multi ? gateway.label : section.name,
      gatewayId: LOCAL_GATEWAY_ID,
    }
  }
  return {
    id: qualifyEntityId(gateway.gatewayId, section.id),
    name: gateway.label,
    gatewayId: gateway.gatewayId,
  }
}

function qualifyChannel(gatewayId: string, channel: Channel): Channel {
  if (gatewayId === LOCAL_GATEWAY_ID) {
    return { ...channel, gatewayId: LOCAL_GATEWAY_ID }
  }
  return {
    ...channel,
    id: qualifyEntityId(gatewayId, channel.id),
    sectionId: qualifyEntityId(gatewayId, channel.sectionId),
    gatewayId,
    coordinatorConversationId:
      channel.coordinatorConversationId !== undefined
        ? qualifyEntityId(gatewayId, channel.coordinatorConversationId)
        : undefined,
  }
}

function qualifySession(gatewayId: string, session: SessionSummary): SessionSummary {
  if (gatewayId === LOCAL_GATEWAY_ID) {
    return { ...session, gatewayId: LOCAL_GATEWAY_ID }
  }
  return {
    ...session,
    id: qualifyEntityId(gatewayId, session.id),
    channelId: qualifyEntityId(gatewayId, session.channelId),
    gatewayId,
  }
}

function qualifyTranscript(gatewayId: string, transcript: Transcript): Transcript {
  if (gatewayId === LOCAL_GATEWAY_ID) return transcript
  return {
    ...transcript,
    sessionId: qualifyEntityId(gatewayId, transcript.sessionId),
  }
}

function qualifyUpdate(gatewayId: string, update: WorkspaceUpdate): WorkspaceUpdate {
  switch (update.kind) {
    case "session":
      return { kind: "session", session: qualifySession(gatewayId, update.session) }
    case "session-removed":
      return {
        kind: "session-removed",
        sessionId: qualifyEntityId(gatewayId, update.sessionId),
        revision: update.revision,
      }
    case "transcript":
      return {
        kind: "transcript",
        transcript: qualifyTranscript(gatewayId, update.transcript),
      }
    case "resync":
    case "chat-places":
      return update
    case "catalog":
    case "runtimes":
      return { ...update, gatewayId }
  }
}

function offlineError(status: GatewayConnectionState): WorkspaceSourceError {
  if (status === "auth-refused") {
    return new WorkspaceSourceError("signed-out")
  }
  return new WorkspaceSourceError("unavailable")
}

/**
 * Create a composite `WorkspaceSource` backed by all gateways in `backing`.
 */
export function multiGatewaySource(
  backing: MultiGatewayWorkspaceBacking,
  chatPlaces?: ChatPlaces,
): WorkspaceSource {
  // Preserve each gateway's last known index across transient disconnects and
  // reconnects so `indexLoaded` never treats an unavailable partition as
  // authoritative session deletions (`removedSince` tombstones).
  const lastKnownIndexByGateway = new Map<string, WorkspaceIndex>()
  let summaries = new Map<string, SessionSummary>()
  let copies: ReadonlySet<string> = new Set()
  let removals: readonly Removal[] = []

  function isRemoved(session: SessionSummary): boolean {
    const at = removedAt(removals, session.id)
    return at !== undefined && at >= session.revision
  }

  const placedAt = (rawId: string): ChatPlace | undefined =>
    chatPlaces?.current().find((place) => place.sessionId === rawId)

  let indexesAwaitingPlaces = 0
  async function readPlaces(): Promise<void> {
    if (!chatPlaces) return
    try {
      await chatPlaces.read()
    } catch {
      return
    }
  }

  function keeperOf(sessionId: string): string {
    const { rawId } = parseQualifiedId(sessionId)
    return placedAt(rawId) ? rawId : sessionId
  }

  function oneChat(update: WorkspaceUpdate): WorkspaceUpdate | null {
    if (update.kind !== "session" && update.kind !== "session-removed") return update
    const id = update.kind === "session" ? update.session.id : update.sessionId
    const { gatewayId, rawId } = parseQualifiedId(id)
    const isHere = gatewayId === LOCAL_GATEWAY_ID
    if (update.kind === "session") {
      if (isRemoved(update.session)) return null
      removals = forgotten(removals, id)
      summaries.set(id, update.session)
    } else if (isHere) {
      removals = remembered(removals, { sessionId: id, revision: update.revision })
      summaries.delete(id)
    }
    const place = placedAt(rawId)
    if (!place) return copies.has(id) ? null : update
    const shown = listedAs(place, boxGatewaysOf(backing))
    if (shown === rawId) return isHere ? update : null
    if (!isHere && id !== shown) return null
    const there = summaries.get(shown)
    if (update.kind === "session-removed")
      return isHere
        ? {
            kind: "session-removed",
            sessionId: shown,
            revision: update.revision + (there?.revision ?? 0),
          }
        : null
    const home = summaries.get(rawId)
    return home ? { kind: "session", session: inItsProject(shown, home, there) } : null
  }

  function resolveOwner(qualifiedId: string): {
    gateway: ManagedWorkspaceGateway
    rawId: string
  } {
    const { gatewayId, rawId } = parseQualifiedId(qualifiedId)
    const gateway = backing.entry(gatewayId)
    if (!gateway) {
      throw new WorkspaceSourceError("unavailable")
    }
    if (
      gateway.gatewayId !== LOCAL_GATEWAY_ID &&
      (gateway.status === "auth-refused" ||
        gateway.status === "disconnected" ||
        gateway.status === "refused")
    ) {
      throw offlineError(gateway.status)
    }
    return { gateway, rawId }
  }

  // A box asleep is woken for a message to it, once, rather than refused:
  // a project's new sessions start there and never fall back to the Mac.
  async function reachable(qualifiedId: string) {
    try {
      return resolveOwner(qualifiedId)
    } catch (error) {
      const { gatewayId } = parseQualifiedId(qualifiedId)
      const entry = backing.entry(gatewayId)
      if (!entry?.boxId || !backing.wake || entry.status === "auth-refused") throw error
      await backing.wake(gatewayId)
      return resolveOwner(qualifiedId)
    }
  }

  return {
    async index(): Promise<WorkspaceIndex> {
      const entries = backing.entries().filter((entry) => entry.listed !== false)
      const activeIds = new Set(entries.map((entry) => entry.gatewayId))
      for (const cachedId of lastKnownIndexByGateway.keys()) {
        if (!activeIds.has(cachedId)) {
          lastKnownIndexByGateway.delete(cachedId)
        }
      }
      if (entries.length === 0) {
        return { sections: [], channels: [], sessions: [] }
      }
      const multi = entries.length > 1
      indexesAwaitingPlaces += 1
      const asked = readPlaces()
      const settled = await Promise.allSettled(
        entries.map(async (gateway) => {
          // M4 / G1: never block local startup waiting on a remote gateway that
          // is not yet connected; once it connects, topology change emits resync.
          if (!readsFrom(gateway)) {
            throw offlineError(gateway.status)
          }
          const idx = await gateway.workspace.index()
          return { gateway, idx }
        }),
      )

      const isHomeRead = settled.some(
        ({ status }, at) =>
          status === "fulfilled" && entries[at].gatewayId === LOCAL_GATEWAY_ID,
      )
      if (isHomeRead) await asked
      indexesAwaitingPlaces -= 1

      const sections: Section[] = []
      const channels: Channel[] = []
      const sessions: SessionSummary[] = []
      let succeeded = 0
      let firstError: unknown = null

      for (let at = 0; at < settled.length; at++) {
        const result = settled[at]
        const gateway = entries[at]
        if (result.status === "fulfilled") {
          succeeded += 1
          const { idx } = result.value
          lastKnownIndexByGateway.set(gateway.gatewayId, idx)
          for (const section of idx.sections) {
            sections.push(qualifySection(gateway, section, multi))
          }
          for (const channel of idx.channels) {
            channels.push(qualifyChannel(gateway.gatewayId, channel))
          }
          for (const session of idx.sessions) {
            sessions.push(qualifySession(gateway.gatewayId, session))
          }
        } else {
          if (firstError === null) firstError = result.reason
          const cached = lastKnownIndexByGateway.get(gateway.gatewayId)
          if (cached) {
            for (const section of cached.sections) {
              sections.push(qualifySection(gateway, section, multi))
            }
            for (const channel of cached.channels) {
              channels.push(qualifyChannel(gateway.gatewayId, channel))
            }
            for (const session of cached.sessions) {
              sessions.push(qualifySession(gateway.gatewayId, session))
            }
          } else {
            // G1: keep a never-loaded offline/connecting gateway visible as a
            // section in the sidebar so its status badge remains visible.
            sections.push({
              id: qualifyEntityId(gateway.gatewayId, "gateway"),
              name: gateway.label,
              gatewayId: gateway.gatewayId,
            })
          }
        }
      }

      if (succeeded === 0 && firstError !== null) {
        throw firstError
      }
      const context = await joinContext(backing)
      const places = chatPlaces?.current() ?? []
      const joined = joinProjects(channels, sessions, context)
      const present = joined.sessions.filter((session) => !isRemoved(session))
      const latest = present.map((session) => {
        const heard = summaries.get(session.id)
        return heard && heard.revision > session.revision
          ? { ...heard, channelId: session.channelId }
          : session
      })
      summaries = new Map(latest.map((session) => [session.id, session]))
      copies = joined.copies
      const chats = joinChats(latest, places, context.boxGateways, joined.copies)
      return {
        sections,
        channels: [...joined.channels],
        sessions: [...chats.sessions],
        chatPlaces: places,
        listedAs: chats.listed,
      }
    },

    async transcript(sessionId: string, freshness?: "fresh"): Promise<Transcript> {
      const { gateway, rawId } = resolveOwner(sessionId)
      const transcript = await gateway.workspace.transcript(rawId, freshness)
      return qualifyTranscript(gateway.gatewayId, transcript)
    },

    subscribe(listener: (update: WorkspaceUpdate) => void): () => void {
      const childUnsubs = new Map<
        string,
        { readonly source: WorkspaceSource; readonly unsub: () => void }
      >()
      let disposed = false

      const syncSubscriptions = () => {
        if (disposed) return
        const current = backing.entries()
        const activeIds = new Set(current.map((entry) => entry.gatewayId))

        for (const [gatewayId, held] of childUnsubs) {
          if (!activeIds.has(gatewayId)) {
            held.unsub()
            childUnsubs.delete(gatewayId)
          }
        }
        for (const entry of current) {
          const existing = childUnsubs.get(entry.gatewayId)
          // B2: re-pairing replaces the underlying WorkspaceSource instance under
          // the same gatewayId — unsubscribe the old one and bind the new one.
          if (existing && existing.source !== entry.workspace) {
            existing.unsub()
            childUnsubs.delete(entry.gatewayId)
          }
          if (!childUnsubs.has(entry.gatewayId)) {
            const unsub = entry.workspace.subscribe((update) => {
              if (disposed) return
              const heard = oneChat(qualifyUpdate(entry.gatewayId, update))
              if (heard) listener(heard)
            })
            childUnsubs.set(entry.gatewayId, { source: entry.workspace, unsub })
          }
        }
      }

      syncSubscriptions()
      const unsubTopology = backing.onTopologyChange(() => {
        if (disposed) return
        syncSubscriptions()
        if (chatPlaces) tellPlaces(chatPlaces.current())
        listener({ kind: "resync" })
      })

      let listed: Readonly<Record<string, string>> = {}
      const tellPlaces = (places: readonly ChatPlace[]) => {
        listed = listedPlaces(places, boxGatewaysOf(backing))
        listener({ kind: "chat-places", places, listedAs: listed })
      }
      const unsubPlaces = chatPlaces?.subscribe((places) => {
        const before = listed
        tellPlaces(places)
        const moved = Object.keys({ ...before, ...listed }).some(
          (id) => listedNow(before, id) !== listedNow(listed, id),
        )
        if (moved && indexesAwaitingPlaces === 0) listener({ kind: "resync" })
      })

      return () => {
        disposed = true
        unsubTopology()
        unsubPlaces?.()
        for (const held of childUnsubs.values()) {
          held.unsub()
        }
        childUnsubs.clear()
      }
    },

    async send(message: OutgoingMessage): Promise<void> {
      const routingId = message.start ? message.start.channelId : message.sessionId
      const { gateway } = await reachable(routingId).catch((error: unknown) =>
        WorkspaceSourceError.beforeAnswerSubmission(error, message.expectedAskId),
      )
      const parsedSession = parseQualifiedId(message.sessionId)
      const rawSessionId =
        parsedSession.gatewayId === gateway.gatewayId
          ? parsedSession.rawId
          : message.sessionId
      const rawMessage: OutgoingMessage = {
        ...message,
        sessionId: rawSessionId,
        start: message.start
          ? {
              ...message.start,
              channelId: parseQualifiedId(message.start.channelId).rawId,
            }
          : undefined,
      }
      await gateway.workspace.send(rawMessage)
    },

    async profiles(sessionId: string, channelId?: string) {
      const { gateway } = await reachable(channelId ?? sessionId)
      const raw = (id: string) => {
        const parsed = parseQualifiedId(id)
        return parsed.gatewayId === gateway.gatewayId ? parsed.rawId : id
      }
      if (!gateway.workspace.profiles) throw new WorkspaceSourceError("not-supported")
      return gateway.workspace.profiles(
        raw(sessionId),
        channelId && parseQualifiedId(channelId).rawId,
      )
    },

    async approve(
      sessionId: string,
      approvalId: string,
      scope: ApprovalScope,
      initiator: Initiator,
      optionId: string,
    ): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.approve(rawId, approvalId, scope, initiator, optionId)
    },

    async deny(
      sessionId: string,
      approvalId: string,
      initiator: Initiator,
      optionId: string,
    ): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.deny(rawId, approvalId, initiator, optionId)
    },

    retryReview(sessionId: string, approvalId: string): void {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      backing.entry(gatewayId)?.workspace.retryReview?.(rawId, approvalId)
    },

    async chatFate(sessionId: string): Promise<ChatFate> {
      const { gateway, rawId } = resolveOwner(sessionId)
      if (!gateway.workspace.chatFate) throw new WorkspaceSourceError("not-supported")
      return gateway.workspace.chatFate(rawId)
    },

    async loadEarlier(sessionId: string, wanted: readonly number[]): Promise<boolean> {
      const { gateway, rawId } = resolveOwner(sessionId)
      return gateway.workspace.loadEarlier
        ? gateway.workspace.loadEarlier(rawId, wanted)
        : false
    },

    async answerQuestion(
      sessionId: string,
      executionId: string,
      questionId: string,
      choices: readonly QuestionChoice[] | null,
      initiator: Initiator,
      key?: string,
    ): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.answerQuestion(
        rawId,
        executionId,
        questionId,
        choices,
        initiator,
        key,
      )
    },

    async comment(sessionId: string, text: string): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      if (!gateway.workspace.comment) throw new WorkspaceSourceError("unavailable")
      await gateway.workspace.comment(rawId, text)
    },

    async startFresh(sessionId: string): Promise<boolean> {
      const { gateway, rawId } = resolveOwner(sessionId)
      if (!gateway.workspace.startFresh) throw new WorkspaceSourceError("unavailable")
      return gateway.workspace.startFresh(rawId)
    },

    async stop(sessionId: string, initiator: Initiator): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.stop(rawId, initiator)
    },

    async setModel(
      sessionId: string,
      selection: ModelSelection,
      attempt: ModelAttempt,
      initiator: Initiator,
    ): Promise<ModelReceipt> {
      const { gateway, rawId } = resolveOwner(sessionId)
      return gateway.workspace.setModel(rawId, selection, attempt, initiator)
    },

    async setAccess(
      sessionId: string,
      mode: AccessMode,
      initiator: Initiator,
    ): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.setAccess(rawId, mode, initiator)
    },

    async setUsageLimitAutoContinue(
      enabled: boolean,
      initiator: Initiator,
    ): Promise<void> {
      const local = backing.entry(LOCAL_GATEWAY_ID)
      if (!local) throw new WorkspaceSourceError("unavailable")
      await local.workspace.setUsageLimitAutoContinue(enabled, initiator)
    },

    async setPinned(
      sessionId: string,
      pinned: boolean,
      initiator: Initiator,
    ): Promise<void> {
      const { gateway, rawId } = resolveOwner(keeperOf(sessionId))
      await gateway.workspace.setPinned(rawId, pinned, initiator)
    },

    async archive(sessionId: string, initiator: Initiator): Promise<void> {
      const { gateway, rawId } = resolveOwner(keeperOf(sessionId))
      await gateway.workspace.archive(rawId, initiator)
    },

    async rename(sessionId: string, title: string, initiator: Initiator): Promise<void> {
      const { gateway, rawId } = resolveOwner(keeperOf(sessionId))
      await gateway.workspace.rename(rawId, title, initiator)
    },

    async fork(sessionId: string, initiator: Initiator): Promise<string> {
      const { gateway, rawId } = resolveOwner(sessionId)
      const forkedRawId = await gateway.workspace.fork(rawId, initiator)
      return qualifyEntityId(gateway.gatewayId, forkedRawId)
    },

    async delete(sessionId: string, initiator: Initiator): Promise<void> {
      const { gateway, rawId } = resolveOwner(keeperOf(sessionId))
      await gateway.workspace.delete(rawId, initiator)
    },

    async markRead(sessionId: string): Promise<void> {
      const { gateway, rawId } = resolveOwner(sessionId)
      await gateway.workspace.markRead(rawId)
    },

    keepFollowing(sessionId: string | null): void {
      if (sessionId === null) {
        for (const entry of backing.entries()) {
          entry.workspace.keepFollowing(null)
        }
        return
      }
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      for (const entry of backing.entries()) {
        entry.workspace.keepFollowing(entry.gatewayId === gatewayId ? rawId : null)
      }
    },
  }
}
