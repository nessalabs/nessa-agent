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
  type NessaClient,
  type Stage,
} from "@nessa/client/internal"
import { supportsOrgGuestReach } from "../../org-link"
import type { ReachedPorts, GuestSource } from "../application/reached-gateways"
import { readChats, readReceived } from "./shares-gateway"

/** How the window connects to its own gateway: the bridged sessions connect the same way. */
export interface BridgedConnect {
  readonly credentialSource: CredentialSource
  readonly stage: Stage
}

export interface ReachedClients<W extends GuestSource> {
  /**
   * The organization the Mac is linked to, when the window is signed in to
   * it: its registry entry and the window's client there. `last` is the
   * entry last found, which the window may reach again.
   */
  organization(last?: string): Promise<
    | {
        readonly gatewayId: string
        readonly organizationId: string
        readonly client: NessaClient
      }
    | "unlinked"
    | "unreachable"
  >
  /** The window's client of its own gateway. */
  mac(): Promise<NessaClient>
  readonly bridged: BridgedConnect
  /** Hears each change of the window's gateways: offers are read again only when the organizations it is connected to change. */
  onGateways(listener: () => void): () => void
  /** The organizations the window is connected to now, by their gateway ids. */
  organizationIds(): readonly string[]
  source(gatewayId: string, connect: () => Promise<NessaClient>): W
  readonly newId: () => string
}

const clientIds = new WeakMap<object, number>()
let clientCount = 0
/** Which client this is: a client replaced after its connection gave up is another one. */
function clientId(client: object): number {
  let id = clientIds.get(client)
  if (id === undefined) {
    clientCount += 1
    id = clientCount
    clientIds.set(client, id)
  }
  return id
}

const lent = new WeakMap<NessaClient, NessaClient>()
/** A handle on a reach's session whose `close` leaves the session open: the reach alone ends it. */
function lend(session: NessaClient): NessaClient {
  let handle = lent.get(session)
  if (handle === undefined) {
    handle = new Proxy(session, {
      get(target, property) {
        if (property === "close") return () => {}
        const value: unknown = Reflect.get(target, property, target)
        return typeof value === "function" ? value.bind(target) : value
      },
    })
    lent.set(session, handle)
  }
  return handle
}

export function reachedPorts<W extends GuestSource>(
  clients: ReachedClients<W>,
): ReachedPorts<NessaClient, W> {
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
        organizationId: found.organizationId,
        offers: async () => {
          const { gatewayKey: own } = await laptop.calls.organization.getLink()
          const { offers } = await found.client.calls.sharing.listShareOffers()
          return {
            offers: offers.filter((offer) => offer.gatewayKey !== own),
          }
        },
        reaches: (changed) =>
          guestReaches({
            org: found.client,
            laptop,
            connect: {
              profile: "product",
              stage: clients.bridged.stage,
              url,
              credentialSource: clients.bridged.credentialSource,
              role: "surface",
              surface: { kind: "desktop", instance: clients.newId() },
              client: { id: "nessa-panel", version: "0.1.0", platform: "browser" },
            },
            changed,
          }),
      }
    },
    received: (session, pages) => readReceived(session.calls, pages),
    chats: (session, channelId) => readChats(session.calls, channelId),
    source: (gatewayId, connect) => clients.source(gatewayId, connect),
    lend,
    onOrganizations(listener) {
      const named = () => [...clients.organizationIds()].sort().join("\n")
      let was = named()
      return clients.onGateways(() => {
        const now = named()
        if (now === was) return
        was = now
        listener()
      })
    },
    open: (session) => session.connectionState.status !== "closed",
  }
}
