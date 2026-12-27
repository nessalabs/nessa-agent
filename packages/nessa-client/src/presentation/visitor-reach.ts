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
  readonly organization: Pick<
    ClientGroups["organization"],
    "listVisitorOffers" | "attestVisitor"
  >
}

export type VisitorOffers<Home extends VisitorHome> = readonly {
  readonly home: Home
  readonly offer: VisitorOffer
}[]

type Closing = { close(): void; onClose(handler: (error: Error) => void): () => void }

type Visiting = Closing & {
  readonly sharing: Pick<ClientGroups["sharing"], "refreshGuest">
}

export type VisitorReachOptions<Client extends Visiting> = {
  readonly homes: readonly VisitorHome[]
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

const sharesNothing = new Set<string>([
  VisitorStatementErrorCode.NotAPerson,
  VisitorStatementErrorCode.SharingInOff,
])

async function offersAt(home: VisitorHome): Promise<VisitorsListOffersResult["items"]> {
  try {
    return (await home.organization.listVisitorOffers()).items
  } catch (error) {
    const code = refusalCode(error)
    if (code !== undefined && sharesNothing.has(code)) return []
    throw error
  }
}

export async function visitorOffers<Home extends VisitorHome>(
  homes: readonly Home[],
): Promise<VisitorOffers<Home>> {
  const read = await Promise.all(
    homes.map(async (home) => (await offersAt(home)).map((offer) => ({ home, offer }))),
  )
  const found = new Map<string, { home: Home; offer: VisitorOffer }>()
  for (const each of read.flat()) {
    const { organization } = each.offer.organization
    if (!found.has(organization)) found.set(organization, each)
  }
  return [...found.values()]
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
    attest: async (organizationId, publicKey) => {
      const offers = await visitorOffers(options.homes)
      const found = offers.find(
        ({ offer }) => offer.organization.organization === organizationId,
      )
      if (found === undefined) throw new NoLongerOffered(organizationId)
      const signed = await found.home.organization.attestVisitor({
        toward: organizationId,
        windowKey: publicKey,
      })
      const dial = visitorDial(await windowKey(), signed.origin, found.offer)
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
