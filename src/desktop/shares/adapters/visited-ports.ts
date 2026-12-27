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
  homes(last: readonly string[]): Promise<{
    readonly homes: readonly VisitingHome[]
    readonly away: readonly string[]
  }>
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
  let last: ReadonlyMap<string, string> = new Map()
  const signedIn = async () => {
    const found = await clients.homes([...last.keys()])
    const homes = found.homes
      .filter(sendsVisitors)
      .map(({ gatewayId, client: { organization }, client }) => ({
        gatewayId,
        id: `${gatewayId}#${clientId(client)}`,
        organization,
      }))
    const away = found.away.flatMap((gatewayId) => {
      const id = last.get(gatewayId)
      return id === undefined ? [] : [[gatewayId, id] as const]
    })
    last = new Map([
      ...away,
      ...homes.map(({ gatewayId, id }) => [gatewayId, id] as const),
    ])
    return { homes, away: away.map(([, id]) => id) }
  }
  return {
    async organization() {
      const from = await signedIn()
      if (from.homes.length === 0)
        return from.away.length > 0 ? "unreachable" : "unlinked"
      return {
        id: "visited",
        offers: async () => {
          const { items, unread } = await visitorOffers(from)
          const offered = items.map(({ home, offer: { organization } }) => ({
            gatewayKey: organization.organization,
            title: organization.name,
            through: home.id,
          }))
          return { items: offered, unread }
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
