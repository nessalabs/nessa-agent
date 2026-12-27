import {
  GuestReaches,
  type GuestReachOutcome,
  type GuestReachPorts,
  type GuestReachView,
} from "../application/guest-reach.js"
import { NessaClientConfig } from "../application/client-config.js"
import type { VisitorConnectOptions } from "../application/options.js"
import { refusalCode } from "../application/refusal-code.js"
import { VISITOR_ROUTE } from "../application/resolve-options.js"
import { visitorDial } from "../application/visitor-dial.js"
import {
  VisitorStatementErrorCode,
  type VisitorOffer,
  type VisitorsListOffersResult,
} from "../generated/product.js"
import type { VisitorDial, WindowKey } from "../ports/visitor-dial.js"
import type { ClientGroups } from "./client-groups.js"
import { untilAborted, waitUnlessAborted } from "./guest-reach.js"

export type VisitorHome = {
  readonly id: string
  readonly organization: Pick<
    ClientGroups["organization"],
    "listVisitorOffers" | "attestVisitor"
  >
}

export type VisitorHomes<Home extends VisitorHome> = {
  readonly homes: readonly Home[]
  readonly away: readonly string[]
}

export type VisitorOffers<Home extends VisitorHome> = {
  readonly items: readonly { readonly home: Home; readonly offer: VisitorOffer }[]
  readonly unread: readonly string[]
}

type Closing = { close(): void; onClose(handler: (error: Error) => void): () => void }

type Visiting = Closing & {
  readonly sharing: Pick<ClientGroups["sharing"], "refreshGuest">
}

export type VisitorReachOptions<Client extends Visiting> = {
  readonly homes: () => Promise<VisitorHomes<VisitorHome>>
  readonly key: () => Promise<WindowKey>
  readonly connect: Omit<
    VisitorConnectOptions,
    "auth" | "credentialSource" | "dial" | "url"
  >
  changed(organizationId: string, view: GuestReachView<Client> | undefined): void
}

class NoLongerOffered extends Error {
  constructor(organizationId: string) {
    super(`${organizationId} no longer shares anything with this person`)
    this.name = "NoLongerOffered"
  }
}

class OffersUnread extends Error {
  constructor(organizationId: string) {
    super(`Whether ${organizationId} still shares something was not read`)
    this.name = "OffersUnread"
  }
}

const sharesNothing = new Set<string>([
  VisitorStatementErrorCode.NotAPerson,
  VisitorStatementErrorCode.SharingInOff,
])

type OffersRead = Pick<VisitorsListOffersResult, "items" | "complete">

async function offersAt(home: VisitorHome): Promise<OffersRead> {
  try {
    return await home.organization.listVisitorOffers()
  } catch (error) {
    const code = refusalCode(error)
    return { items: [], complete: code !== undefined && sharesNothing.has(code) }
  }
}

export async function visitorOffers<Home extends VisitorHome>({
  homes,
  away,
}: VisitorHomes<Home>): Promise<VisitorOffers<Home>> {
  const read = await Promise.all(
    homes.map(async (home) => ({ home, ...(await offersAt(home)) })),
  )
  const found = new Map<string, { home: Home; offer: VisitorOffer }>()
  for (const { home, items } of read)
    for (const offer of items) {
      const { organization } = offer.organization
      if (!found.has(organization)) found.set(organization, { home, offer })
    }
  return {
    items: [...found.values()],
    unread: [
      ...away,
      ...read.filter((each) => !each.complete).map((each) => each.home.id),
    ],
  }
}

export function visitorReachOutcome(error: unknown): GuestReachOutcome {
  return error instanceof NoLongerOffered ? "ended" : "retry"
}

export function visitorReaches<Client extends Visiting>(
  options: VisitorReachOptions<Client>,
  connect: (options: VisitorConnectOptions) => Promise<Client>,
): GuestReaches<Client> {
  return new GuestReaches(visitorReachPorts(options, connect), options.changed)
}

type Vouched = { readonly origin: string; readonly dial: VisitorDial }
type Way = Vouched & { readonly statement: string }

function socketUrl(origin: string): string {
  const url = new URL(origin)
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:"
  url.pathname = VISITOR_ROUTE
  return url.toString()
}

function visitorReachPorts<Client extends Visiting>(
  options: VisitorReachOptions<Client>,
  connect: (options: VisitorConnectOptions) => Promise<Client>,
): GuestReachPorts<Client> {
  const once = new NessaClientConfig({
    retry: { maxAttempts: 1 },
    reconnect: { enabled: false },
    requestTimeoutMs: options.connect.config?.requestTimeoutMs,
  })
  let key: Promise<WindowKey> | undefined
  const vouched = new Map<string, Vouched>()
  const ways = new Map<string, Way>()
  const live = new Map<string, Client>()
  const windowKey = () => {
    key ??= options.key()
    key.catch(() => {
      key = undefined
    })
    return key
  }
  return {
    guestKey: async () => (await windowKey()).publicKey,
    attest: async (organizationId, publicKey, through) => {
      const { homes, away } = await options.homes()
      const home = homes.find((each) => each.id === through)
      if (home === undefined)
        throw through !== undefined && away.includes(through)
          ? new OffersUnread(organizationId)
          : new NoLongerOffered(organizationId)
      const { items, complete } = await offersAt(home)
      const offer = items.find(
        (each) => each.organization.organization === organizationId,
      )
      if (offer === undefined)
        throw complete
          ? new NoLongerOffered(organizationId)
          : new OffersUnread(organizationId)
      const signed = await home.organization.attestVisitor({
        toward: organizationId,
        windowKey: publicKey,
      })
      const dial = visitorDial(await windowKey(), signed.origin, offer)
      vouched.set(organizationId, { origin: signed.origin, dial })
      return signed
    },
    dial: async (organizationId, statement) => {
      const by = vouched.get(organizationId)
      if (by === undefined) throw new NoLongerOffered(organizationId)
      ways.set(organizationId, { ...by, statement })
      await live.get(organizationId)?.sharing.refreshGuest({ statement })
      return organizationId
    },
    hangUp: async (organizationId) => {
      vouched.delete(organizationId)
      ways.delete(organizationId)
      live.delete(organizationId)
    },
    open: async (organizationId, signal) => {
      const way = ways.get(organizationId)
      if (way === undefined) throw new NoLongerOffered(organizationId)
      const session = await untilAborted(
        () =>
          connect({
            ...options.connect,
            url: socketUrl(way.origin),
            auth: { credential: way.statement },
            dial: way.dial,
            config: once,
          }),
        (session) => session.close(),
        signal,
      )
      live.set(organizationId, session)
      session.onClose(() => {
        if (live.get(organizationId) === session) live.delete(organizationId)
      })
      return session
    },
    closed: (session) =>
      new Promise((resolve) => {
        session.onClose(resolve)
      }),
    close: (session) => session.close(),
    outcome: visitorReachOutcome,
    startsAgain: true,
    wait: waitUnlessAborted,
  }
}
