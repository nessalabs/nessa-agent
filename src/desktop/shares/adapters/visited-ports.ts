import {
  ProductMethod,
  visitorOffers,
  visitorReaches,
  type WindowClient,
} from "@nessa/client/internal"
import type { GuestSource, ReachedPorts } from "../application/reached-gateways"
import { reachingAs, sessionPorts, type ReachingWindow } from "./reached-ports"

export interface VisitingHome {
  readonly gatewayId: string
  readonly client: WindowClient
}

export interface VisitingClients<W extends GuestSource> extends ReachingWindow<W> {
  homes(
    last: readonly string[],
  ): Promise<{ readonly homes: readonly VisitingHome[]; readonly complete: boolean }>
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
  const signedIn = async () => {
    const { homes: found, complete } = await clients.homes(last)
    const homes = found.filter(sendsVisitors)
    const ids = homes.map((home) => home.gatewayId)
    last = complete ? ids : [...new Set([...last, ...ids])]
    return { homes: homes.map((home) => home.client), complete }
  }
  return {
    async organization() {
      const from = await signedIn()
      if (from.homes.length === 0) return from.complete ? "unlinked" : "unreachable"
      return {
        id: "visited",
        offers: async () => {
          const { items, complete } = await visitorOffers(from)
          const offered = items.map(({ offer: { organization } }) => ({
            gatewayKey: organization.organization,
            title: organization.name,
          }))
          return { items: offered, complete }
        },
        reaches: (changed) =>
          visitorReaches({
            homes: signedIn,
            connect: reachingAs(clients.newId),
            changed,
          }),
      }
    },
    ...sessionPorts(clients),
  }
}
