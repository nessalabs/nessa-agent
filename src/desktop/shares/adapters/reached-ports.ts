/**
 * The reaches over the window's clients: the organization the Mac is linked
 * to and the window is signed in to (as the person there), the Mac's own
 * client (which holds the guest key and bridges), and how the window
 * connects to the Mac with its own credential, which each bridged session
 * presents again (`guestReaches` in `@nessa/client`).
 */
import {
  guestReaches,
  type CredentialSource,
  type Stage,
  type WindowClient,
} from "@nessa/client/internal"
import { supportsOrgGuestReach } from "../../org-link"
import type { ReachedPorts, GuestSource } from "../application/reached-gateways"
import { offeredGateways } from "../model/reached"
import { readChats, readReceived } from "./shares-gateway"

/** How the window connects to its own gateway: the bridged sessions connect the same way. */
export interface BridgedConnect {
  readonly credentialSource: CredentialSource
  readonly stage: Stage
}

export interface ReachingWindow<W extends GuestSource> {
  /** Hears each change of the window's gateways: offers are read again only when the organizations it is connected to change. */
  onGateways(listener: () => void): () => void
  /** The organizations the window is connected to now, by their gateway ids. */
  organizationIds(): readonly string[]
  source(gatewayId: string, connect: () => Promise<WindowClient>): W
  readonly newId: () => string
}

export interface ReachedClients<W extends GuestSource> extends ReachingWindow<W> {
  /**
   * The organization the Mac is linked to, when the window is signed in to
   * it: its registry entry and the window's client there. `last` is the
   * entry last found, which the window may reach again.
   */
  organization(last?: string): Promise<
    | {
        readonly gatewayId: string
        readonly organizationId: string
        readonly client: WindowClient
      }
    | "unlinked"
    | "unreachable"
  >
  /** The window's client of its own gateway. */
  mac(): Promise<WindowClient>
  readonly bridged: BridgedConnect
}

const clientIds = new WeakMap<object, number>()
let clientCount = 0
/** Which client this is: a client replaced after its connection gave up is another one. */
export function clientId(client: object): number {
  let id = clientIds.get(client)
  if (id === undefined) {
    clientCount += 1
    id = clientCount
    clientIds.set(client, id)
  }
  return id
}

const lent = new WeakMap<WindowClient, WindowClient>()
/** A handle on a reach's session whose `close` leaves the session open: the reach alone ends it. */
function lend(session: WindowClient): WindowClient {
  let handle = lent.get(session)
  if (handle === undefined) {
    handle = Object.create(session, { close: { value: () => {} } }) as WindowClient
    lent.set(session, handle)
  }
  return handle
}

export function reachingAs(newId: () => string) {
  return {
    profile: "product",
    role: "surface",
    surface: { kind: "desktop", instance: newId() },
    client: { id: "nessa-panel", version: "0.1.0", platform: "browser" },
  } as const
}

export function sessionPorts<W extends GuestSource>(
  window: ReachingWindow<W>,
): Omit<ReachedPorts<WindowClient, W>, "organization"> {
  return {
    received: (session, pages) => readReceived(session, pages),
    chats: (session, channelId) => readChats(session, channelId),
    source: (gatewayId, connect) => window.source(gatewayId, connect),
    lend,
    onOrganizations(listener) {
      const named = () => [...window.organizationIds()].sort().join("\n")
      let was = named()
      return window.onGateways(() => {
        const now = named()
        if (now === was) return
        was = now
        listener()
      })
    },
    open: (session) => session.connectionState.status !== "closed",
  }
}

export function reachedPorts<W extends GuestSource>(
  clients: ReachedClients<W>,
): ReachedPorts<WindowClient, W> {
  let last: string | undefined
  return {
    async organization() {
      const found = await clients.organization(last)
      if (found === "unlinked") last = undefined
      if (typeof found === "string") return found
      if (!supportsOrgGuestReach(found.client)) {
        last = undefined
        return "unlinked"
      }
      last = found.gatewayId
      const laptop = await clients.mac()
      const url = laptop.sessionUrl
      if (url === undefined) return "unreachable"
      return {
        id: `${found.gatewayId}#${clientId(found.client)}#${clientId(laptop)}`,
        offers: async () => {
          const { gatewayKey: own } = await laptop.organization.getLink()
          const { items: offers } = await found.client.sharing.listShareOffers()
          const items = offeredGateways(
            found.organizationId,
            offers.filter((offer) => offer.gatewayKey !== own),
          )
          return { items, complete: true }
        },
        reaches: (changed) =>
          guestReaches({
            org: found.client,
            laptop,
            connect: {
              ...reachingAs(clients.newId),
              stage: clients.bridged.stage,
              url,
              credentialSource: clients.bridged.credentialSource,
            },
            changed,
          }),
      }
    },
    ...sessionPorts(clients),
  }
}
