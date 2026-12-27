import {
  guestReaches,
  type CredentialSource,
  type Stage,
  type WindowClient,
} from "@nessa/client/internal"
import { supportsOrgGuestReach } from "../../org-link"
import type { ReachedPorts, GuestSource } from "../application/reached-gateways"
import { readChats, readReceived } from "./shares-gateway"

export interface BridgedConnect {
  readonly credentialSource: CredentialSource
  readonly stage: Stage
}

export interface ReachedClients<W extends GuestSource> {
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
  onGateways(listener: () => void): () => void
  organizationIds(): readonly string[]
  source(gatewayId: string, connect: () => Promise<WindowClient>): W
  readonly newId: () => string
}

const clientIds = new WeakMap<object, number>()
let clientCount = 0
function clientId(client: object): number {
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
        organizationId: found.organizationId,
        offers: async () => {
          const { gatewayKey: own } = await laptop.organization.getLink()
          const { items: offers } = await found.client.sharing.listShareOffers()
          return {
            items: offers.filter((offer) => offer.gatewayKey !== own),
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
    received: (session, pages) => readReceived(session, pages),
    chats: (session, channelId) => readChats(session, channelId),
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
