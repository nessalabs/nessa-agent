import {
  ProductMethod,
  visitorOffers,
  visitorReaches,
  type WindowClient,
} from "@nessa/client/internal"
import type { GuestSource, ReachedPorts } from "../application/reached-gateways"
import { clientId, reachingAs, sessionPorts, type ReachingWindow } from "./reached-ports"

export interface VisitingHome {
  readonly gatewayId: string
  readonly client: WindowClient
}

export interface VisitingClients<W extends GuestSource> extends ReachingWindow<W> {
  homes(last: readonly string[]): Promise<readonly VisitingHome[] | "unreachable">
}

function sendsVisitors({ client }: VisitingHome): boolean {
  const { methods } = client.productSession
  return (
    methods.includes(ProductMethod.VisitorsListOffers) &&
    methods.includes(ProductMethod.VisitorsAttest)
  )
}

export function visitedPorts<W extends GuestSource>(
  clients: VisitingClients<W>,
): ReachedPorts<WindowClient, W> {
  let last: readonly string[] = []
  return {
    async organization() {
      const found = await clients.homes(last)
      if (found === "unreachable") return found
      const homes = found.filter(sendsVisitors)
      last = homes.map((home) => home.gatewayId)
      if (homes.length === 0) return "unlinked"
      const from = homes.map((home) => home.client)
      return {
        id: homes.map((home) => `${home.gatewayId}#${clientId(home.client)}`).join(),
        offers: async () =>
          (await visitorOffers(from)).map(({ offer: { organization } }) => ({
            gatewayKey: organization.organization,
            title: organization.name,
          })),
        reaches: (changed) =>
          visitorReaches({ homes: from, connect: reachingAs(clients.newId), changed }),
      }
    },
    ...sessionPorts(clients),
  }
}
