import type { GuestReachPorts, GuestReaches } from "../application/guest-reach.js"
import type { GatewayClient } from "../presentation/gateway-client.js"
import {
  guestReachPorts,
  guestReaches,
  type Connect,
  type GuestReachOptions,
} from "../presentation/guest-reach.js"

export type GuestReach<Client extends GatewayClient> = {
  guestReaches(options: GuestReachOptions<Client>): GuestReaches<Client>
  guestReachPorts(options: GuestReachOptions<Client>): GuestReachPorts<Client>
}

export function guestReachThrough<Client extends GatewayClient>(
  connect: Connect<Client>,
): GuestReach<Client> {
  return {
    guestReaches: (options) => guestReaches(options, connect),
    guestReachPorts: (options) => guestReachPorts(options, connect),
  }
}
