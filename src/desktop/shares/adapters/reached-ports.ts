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

export interface BridgedConnect {
  readonly credentialSource: CredentialSource
  readonly stage: Stage
}

export interface ReachingWindow<W extends GuestSource> {
  onGateways(listener: () => void): () => void
  organizationIds(): readonly string[]
  onClient(listener: (client: object) => void): () => void
  source(gatewayId: string, connect: () => Promise<WindowClient>): W
  readonly newId: () => string
}

export interface ReachedClients<W extends GuestSource> extends ReachingWindow<W> {
  organization(last?: string): Promise<
    | {
        readonly gatewayId: string
        readonly organizationId: string
        readonly client: WindowClient
      }
    | "unlinked"
    | "unreachable"
  >
  mac(): Promise<WindowClient>
  readonly bridged: BridgedConnect
}

const clientIds = new WeakMap<object, number>()
let clientCount = 0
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
      let client = 0
      let was: string | undefined
      const named = () => [client, ...[...window.organizationIds()].sort()].join("\n")
      const moved = () => {
        const now = named()
        if (was === undefined || now === was) return
        was = now
        listener()
      }
      const offGateways = window.onGateways(moved)
      const offClient = window.onClient((next) => {
        client = clientId(next)
        moved()
      })
      was = named()
      return () => {
        offGateways()
        offClient()
      }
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
          return { items, unread: [] }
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
