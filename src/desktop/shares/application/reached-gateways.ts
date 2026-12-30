import type { SessionSummary as ConversationRow } from "@nessa/client/internal"
import type { GuestChat } from "../../workspace"
import {
  offersToReach,
  reachedAnswered,
  reachedAway,
  reachedOffers,
  reachedProjectChats,
  reachedProjects,
  reachedRestarted,
  reachedUnread,
  reachedShown,
  type OfferedGateway,
  type Reached,
  type ReachedGateway,
  type ReachShown,
} from "../model/reached"
import {
  RECEIVED_PAGES,
  knownSubjectName,
  type Candidates,
  type SharesRead,
} from "../model/shares"

export interface ReachView<S> {
  readonly shown: ReachShown
  readonly session?: S
}

export interface Reaches {
  read(offers: { readonly items: readonly OfferedGateway[] }): void
  stop(): Promise<void>
}

export interface ReachOrganization<S> {
  readonly id: string
  offers(): Promise<{
    readonly items: readonly OfferedGateway[]
    readonly unread: readonly string[]
  }>
  reaches(changed: (gatewayKey: string, view: ReachView<S> | undefined) => void): Reaches
}

export interface GuestSource {
  guests(chats: readonly GuestChat[]): void
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
  dispose(): void
}

export interface ReachedPorts<S, W extends GuestSource> {
  organization(): Promise<ReachOrganization<S> | "unlinked" | "unreachable">
  received(session: S, pages: number): Promise<SharesRead>
  chats(
    session: S,
    channelId: string,
  ): Promise<{ readonly rows: readonly ConversationRow[]; readonly complete: boolean }>
  onOrganizations(listener: () => void): () => void
  open(session: S): boolean
  source(gatewayId: string, connect: () => Promise<S>): W
  lend(session: S): S
}

export interface ReachedEntry<W> {
  readonly gatewayKey: string
  readonly gatewayId: string
  readonly title: string
  readonly live: boolean
  readonly source: W
}

export interface ReachedGateways<W> {
  read(pages?: number): void
  reached(): Reached
  asked(): number
  entries(): readonly ReachedEntry<W>[]
  subscribe(listener: () => void): () => void
  onOrganizations(listener: () => void): () => void
  setCandidates?(candidates: Candidates | undefined): void
  stop(): Promise<void>
}

export function reachedGatewayId(gatewayKey: string, route: number): string {
  return `guest:${gatewayKey}.${route}`
}

export const isReachedGatewayId = (gatewayId: string): boolean =>
  gatewayId.startsWith("guest:")

export function lastingGatewayId(gatewayId: string): string {
  return isReachedGatewayId(gatewayId) ? gatewayId.replace(/\.\d+$/, "") : gatewayId
}

export function reachedGuests(
  gateway: ReachedGateway,
  candidates?: Candidates,
): readonly GuestChat[] {
  const away = reachedAway(gateway) ? gateway.title : undefined
  const ownerName = gateway.from ? knownSubjectName(gateway.from, candidates) : undefined
  return gateway.chats.map((chat) => ({
    conversationId: chat.conversationId,
    access: chat.access,
    ...(ownerName === undefined ? {} : { ownerName }),
    ...(chat.title === undefined ? {} : { title: chat.title }),
    ...(chat.channelId === undefined ? {} : { channelId: chat.channelId }),
    ...(chat.row === undefined ? {} : { row: chat.row as ConversationRow }),
    ...(away === undefined ? {} : { away }),
  }))
}

class Unavailable extends Error {
  constructor(gatewayKey: string, shown: string) {
    super(`The personal gateway ${gatewayKey} is ${shown}`)
    this.name = "ReachUnavailable"
  }
}

export interface ReadCount {
  asked(): number
  next(): number
}

export function readCount(): ReadCount {
  let asked = 0
  return { asked: () => asked, next: () => (asked += 1) }
}

export function reachedGateways<S, W extends GuestSource>(
  ports: ReachedPorts<S, W>,
  count: ReadCount = readCount(),
): ReachedGateways<W> {
  let held: Reached = new Map()
  let known: Candidates | undefined
  let generations = 0
  let chatsAsked = 0
  let offersAsked = 0
  let ending = false
  let pages = RECEIVED_PAGES
  let running: { id: string; reaches: Reaches } | undefined
  const signedIn = new Map<string, S>()
  const sources = new Map<
    string,
    { route: number; source: W; off: () => void; entry: ReachedEntry<W> }
  >()
  const waiting = new Map<
    string,
    { promise: Promise<S>; resolve: (s: S) => void; reject: (e: unknown) => void }
  >()
  const listeners = new Set<() => void>()
  const newestAsked = new Map<string, number>()

  const liveSession = (gatewayKey: string): S | undefined => {
    const session = signedIn.get(gatewayKey)
    return held.get(gatewayKey)?.shown === "live" &&
      session !== undefined &&
      ports.open(session)
      ? session
      : undefined
  }

  const settleWaiting = (gatewayKey: string) => {
    const wait = waiting.get(gatewayKey)
    if (!wait) return
    const gateway = held.get(gatewayKey)
    const session = liveSession(gatewayKey)
    if (session !== undefined) {
      waiting.delete(gatewayKey)
      wait.resolve(ports.lend(session))
    } else if (gateway?.shown !== "opening" && gateway?.shown !== "live") {
      waiting.delete(gatewayKey)
      wait.reject(new Unavailable(gatewayKey, gateway?.shown ?? "gone"))
    }
  }

  const connect = (gatewayKey: string, route: number) => (): Promise<S> => {
    const gateway = held.get(gatewayKey)
    if (!gateway || gateway.route !== route)
      return Promise.reject(new Unavailable(gatewayKey, "gone"))
    const session = liveSession(gatewayKey)
    if (session !== undefined) return Promise.resolve(ports.lend(session))
    if (gateway.shown !== "opening" && gateway.shown !== "live")
      return Promise.reject(new Unavailable(gatewayKey, gateway.shown))
    let wait = waiting.get(gatewayKey)
    if (!wait) {
      let resolve: (s: S) => void = () => {}
      let reject: (e: unknown) => void = () => {}
      const promise = new Promise<S>((yes, no) => {
        resolve = yes
        reject = no
      })
      promise.catch(() => {})
      wait = { promise, resolve, reject }
      waiting.set(gatewayKey, wait)
    }
    return wait.promise
  }

  const sync = () => {
    for (const [gatewayKey, kept] of sources) {
      if (held.get(gatewayKey)?.route === kept.route) continue
      sources.delete(gatewayKey)
      kept.off()
      kept.source.guests([])
      kept.source.dispose()
    }
    for (const gateway of held.values()) {
      let kept = sources.get(gateway.gatewayKey)
      if (!kept) {
        const source = ports.source(
          reachedGatewayId(gateway.gatewayKey, gateway.route),
          connect(gateway.gatewayKey, gateway.route),
        )
        const off = source.onGuestRefused(() => ask(gateway.gatewayKey))
        kept = {
          route: gateway.route,
          source,
          off,
          entry: entryOf(gateway, source),
        }
        sources.set(gateway.gatewayKey, kept)
      } else if (
        kept.entry.title !== gateway.title ||
        kept.entry.live !== (gateway.shown === "live")
      )
        kept.entry = entryOf(gateway, kept.source)
      kept.source.guests(reachedGuests(gateway, known))
    }
  }

  const entryOf = (gateway: ReachedGateway, source: W): ReachedEntry<W> => ({
    gatewayKey: gateway.gatewayKey,
    gatewayId: reachedGatewayId(gateway.gatewayKey, gateway.route),
    title: gateway.title,
    live: gateway.shown === "live",
    source,
  })

  const set = (next: Reached) => {
    if (next === held || (ending && next.size > 0)) return
    held = next
    sync()
    for (const gatewayKey of [...waiting.keys()]) settleWaiting(gatewayKey)
    for (const listener of [...listeners]) listener()
  }

  const ask = (gatewayKey: string) => {
    const gateway = held.get(gatewayKey)
    const session = liveSession(gatewayKey)
    if (ending || gateway === undefined || session === undefined) return
    const seq = count.next()
    newestAsked.set(gatewayKey, seq)
    const { generation } = gateway
    ports.received(session, pages).then(
      (value) => {
        const was = held.get(gatewayKey)?.read
        set(reachedAnswered(held, gatewayKey, generation, seq, value))
        const now = held.get(gatewayKey)
        if (now?.read !== undefined && now.read !== was)
          for (const channelId of reachedProjects(now))
            askChats(gatewayKey, generation, channelId)
      },
      (error: unknown) => {
        if (newestAsked.get(gatewayKey) === seq)
          set(reachedUnread(held, gatewayKey, generation))
        console.warn("A personal gateway's shares were not read", gatewayKey, error)
      },
    )
  }

  const askChats = (gatewayKey: string, generation: number, channelId: string) => {
    const session = liveSession(gatewayKey)
    if (
      ending ||
      session === undefined ||
      held.get(gatewayKey)?.generation !== generation
    )
      return
    chatsAsked += 1
    const seq = chatsAsked
    const settle = (answer?: { rows: readonly ConversationRow[]; complete: boolean }) =>
      set(
        reachedProjectChats(held, gatewayKey, generation, channelId, {
          seq,
          ...(answer ? { answer } : {}),
        }),
      )
    ports.chats(session, channelId).then(settle, () => settle())
  }

  const changed =
    (id: string) => (gatewayKey: string, view: ReachView<S> | undefined) => {
      if (running?.id !== id) return
      if (view?.session === undefined) signedIn.delete(gatewayKey)
      else signedIn.set(gatewayKey, view.session)
      if (view === undefined) return
      set(reachedShown(held, gatewayKey, view.shown))
      if (view.shown === "live") ask(gatewayKey)
      settleWaiting(gatewayKey)
    }

  const letGo = async () => {
    const was = running
    running = undefined
    signedIn.clear()
    if (held.size > 0) set(new Map())
    await was?.reaches.stop()
  }

  const restart = async () => {
    const was = running
    running = undefined
    signedIn.clear()
    set(reachedRestarted(held, () => ++generations))
    await was?.reaches.stop()
  }

  let turn: Promise<void> = Promise.resolve()
  const inTurn = (step: () => Promise<void>): Promise<void> => {
    const next = turn.then(step)
    turn = next.catch(() => {})
    return next
  }

  const read = async (mine: number) => {
    if (ending || mine !== offersAsked) return
    const organization = await ports.organization()
    if (ending || mine !== offersAsked) return
    if (organization === "unreachable") return
    if (organization === "unlinked") {
      await letGo()
      return
    }
    if (running && running.id !== organization.id) await restart()
    const { items, unread } = await organization.offers()
    if (ending || mine !== offersAsked) return
    const offers = offersToReach(held, items, unread)
    if (!running)
      running = {
        id: organization.id,
        reaches: organization.reaches(changed(organization.id)),
      }
    running.reaches.read({ items: offers })
    set(reachedOffers(held, offers, () => ++generations))
    for (const gatewayKey of held.keys()) ask(gatewayKey)
  }

  return {
    read(more) {
      if (more !== undefined) pages = more
      offersAsked += 1
      const mine = offersAsked
      inTurn(() => read(mine)).catch((error: unknown) =>
        console.warn("The organization's offers were not read", error),
      )
    },
    reached: () => held,
    asked: count.asked,
    onOrganizations: (listener) => ports.onOrganizations(listener),
    setCandidates(candidates) {
      if (known === candidates) return
      known = candidates
      sync()
    },
    entries: () => [...sources.values()].map((kept) => kept.entry),
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    async stop() {
      offersAsked += 1
      await inTurn(async () => {
        ending = true
        try {
          await letGo()
        } finally {
          ending = false
        }
      })
    },
  }
}
