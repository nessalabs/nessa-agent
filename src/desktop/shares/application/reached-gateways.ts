/**
 * The window's reaches of other people's personal gateways, through its own
 * gateway (`docs/state/services/desktop/workspace/teammate-reach.md`): the
 * one owner of which gateways the window reaches, what each shows, what each
 * last said it shares with the person, and the guest-only conversation source
 * each gateway's chats open in. `guestReaches` (`@nessa/client`) owns every
 * reach's own loop; this keeps the window's side of it.
 */
import type { ShareApi } from "@nessa/client"
import type { GuestChat } from "../../workspace"
import {
  offeredGateways,
  reachedAnswered,
  reachedAway,
  reachedOffers,
  reachedRestarted,
  reachedShown,
  type Reached,
  type ReachedGateway,
  type ReachShown,
} from "../model/reached"
import { RECEIVED_PAGES, type SharesRead } from "../model/shares"

type ShareOffersResult = Awaited<ReturnType<ShareApi["offers"]>>

/** One reach's view, as `guestReaches` tells it. */
export interface ReachView<S> {
  readonly shown: ReachShown
  readonly session?: S
}

/** The reaches the window runs, over one organization. */
export interface Reaches {
  read(offers: ShareOffersResult): void
  stop(): Promise<void>
}

/** The organization the window reaches gateways through, as the person there. */
export interface ReachOrganization<S> {
  /**
   * Which organization, over which clients: reaches over another one, or
   * over a client since replaced, are not this one's.
   */
  readonly id: string
  offers(): Promise<ShareOffersResult>
  /** Starts the reaches, each told as it changes. */
  reaches(changed: (gatewayKey: string, view: ReachView<S> | undefined) => void): Reaches
}

/** The conversations of one reached gateway, which only its guest chats open in. */
export interface GuestSource {
  guests(chats: readonly GuestChat[]): void
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void): () => void
  dispose(): void
}

export interface ReachedPorts<S, W extends GuestSource> {
  /**
   * The organization the window reaches through now; `unlinked` when the Mac
   * is linked to none, `unreachable` when it is linked but the window can't
   * reach that organization now.
   */
  organization(): Promise<ReachOrganization<S> | "unlinked" | "unreachable">
  /** What a gateway shares with the person, read over its live session, at most `pages` pages. */
  received(session: S, pages: number): Promise<SharesRead>
  /** Hears each change of which organizations the window is signed in to or connected to. */
  onOrganizations(listener: () => void): () => void
  /** Waits `ms`. */
  wait(ms: number): Promise<void>
  /** How long a reach's ending is waited for before the next reaches start. */
  readonly hangUpMs: number
  /** Whether a session is still open: a closed one is not lent, and a source waits for the next. */
  open(session: S): boolean
  /** A guest-only source for one gateway, connecting to its live session. */
  source(gatewayKey: string, connect: () => Promise<S>): W
  /**
   * The reach's session as a source may hold it: the reach alone ends it, so
   * the source closing its handle leaves the session open.
   */
  lend(session: S): S
}

/** A reached gateway's guest-only source, as the window's conversations route to it. */
export interface ReachedEntry<W> {
  readonly gatewayKey: string
  readonly gatewayId: string
  readonly title: string
  readonly live: boolean
  readonly source: W
}

export interface ReachedGateways<W> {
  /** Reads the offers again, and what each live gateway shares, at most `pages` pages each from now on. */
  read(pages?: number): void
  /** What the window holds of each reached gateway. */
  reached(): Reached
  entries(): readonly ReachedEntry<W>[]
  /** Hears each change of `reached` or `entries`. */
  subscribe(listener: () => void): () => void
  /** Hears each change of which organizations the window is signed in to: a time to read again. */
  onOrganizations(listener: () => void): () => void
  /** Ends every reach and holds nothing; a later read starts again. */
  stop(): Promise<void>
}

/**
 * The window's own id for a gateway's route: never one the registry holds,
 * kept while the window holds the gateway, and another once it is offered
 * again, so a new source's chats never meet what the window kept of an
 * earlier one.
 */
export function reachedGatewayId(gatewayKey: string, route: number): string {
  return `guest:${gatewayKey}.${route}`
}

/** A gateway's guest chats as its source is told them: each says the gateway is away while it is. */
export function reachedGuests(gateway: ReachedGateway): readonly GuestChat[] {
  const away = reachedAway(gateway) ? gateway.title : undefined
  return gateway.chats.map((chat) => ({
    conversationId: chat.conversationId,
    access: chat.access,
    ...(chat.title === undefined ? {} : { title: chat.title }),
    ...(away === undefined ? {} : { away }),
  }))
}

class Unavailable extends Error {
  constructor(gatewayKey: string, shown: string) {
    super(`The personal gateway ${gatewayKey} is ${shown}`)
    this.name = "ReachUnavailable"
  }
}

export function reachedGateways<S, W extends GuestSource>(
  ports: ReachedPorts<S, W>,
): ReachedGateways<W> {
  let held: Reached = new Map()
  let generations = 0
  let asked = 0
  let offersAsked = 0
  let ending = false
  let pages = RECEIVED_PAGES
  let running: { id: string; reaches: Reaches } | undefined
  const sessions = new Map<string, S>()
  const sources = new Map<
    string,
    { route: number; source: W; off: () => void; entry: ReachedEntry<W> }
  >()
  const waiting = new Map<
    string,
    { promise: Promise<S>; resolve: (s: S) => void; reject: (e: unknown) => void }
  >()
  const listeners = new Set<() => void>()

  const liveSession = (gatewayKey: string): S | undefined => {
    const session = sessions.get(gatewayKey)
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

  /** The sources follow what is held: one per gateway for as long as it keeps its route, told its chats. */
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
          gateway.gatewayKey,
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
      kept.source.guests(reachedGuests(gateway))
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

  /** Asks a live gateway what it shares; the answer is taken as `reachedAnswered` says. */
  const ask = (gatewayKey: string) => {
    const gateway = held.get(gatewayKey)
    const session = liveSession(gatewayKey)
    if (ending || gateway === undefined || session === undefined) return
    asked += 1
    const seq = asked
    const { generation } = gateway
    ports.received(session, pages).then(
      (value) => set(reachedAnswered(held, gatewayKey, generation, seq, value)),
      (error: unknown) =>
        console.warn("A personal gateway's shares were not read", gatewayKey, error),
    )
  }

  const changed =
    (id: string) => (gatewayKey: string, view: ReachView<S> | undefined) => {
      if (running?.id !== id) return
      if (view?.session === undefined) sessions.delete(gatewayKey)
      else sessions.set(gatewayKey, view.session)
      if (view === undefined) return
      set(reachedShown(held, gatewayKey, view.shown))
      if (view.shown === "live") ask(gatewayKey)
      settleWaiting(gatewayKey)
    }

  /** The reaches before hang up, for as long as `ports.hangUpMs` allows: one stuck never holds every later read. */
  const hangUp = (was: { reaches: Reaches } | undefined) =>
    was === undefined
      ? Promise.resolve()
      : Promise.race([was.reaches.stop(), ports.wait(ports.hangUpMs)])

  const letGo = async () => {
    const was = running
    running = undefined
    sessions.clear()
    if (held.size > 0) set(new Map())
    await hangUp(was)
  }

  /** The clients the reaches ran over were replaced: they start again, and every gateway keeps its route and chats. */
  const restart = async () => {
    const was = running
    running = undefined
    sessions.clear()
    set(reachedRestarted(held, () => ++generations))
    await hangUp(was)
  }

  let turn: Promise<void> = Promise.resolve()
  /** Reads and endings run one at a time: a new reach starts only once the one before has hung up. */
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
    const offers = await organization.offers()
    if (ending || mine !== offersAsked) return
    if (!running)
      running = {
        id: organization.id,
        reaches: organization.reaches(changed(organization.id)),
      }
    running.reaches.read(offers)
    set(reachedOffers(held, offeredGateways(offers.offers), () => ++generations))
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
    onOrganizations: (listener) => ports.onOrganizations(listener),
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
