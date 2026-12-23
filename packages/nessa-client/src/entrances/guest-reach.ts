import type { GuestReachPorts, GuestReaches } from "../application/guest-reach.js"
import {
  guestReachPorts as portsThrough,
  guestReaches as reachesThrough,
  type GuestReachOptions as ReachOptions,
} from "../presentation/guest-reach.js"
import { NessaClient } from "./nessa-client.js"

export type GuestReachOptions = ReachOptions<NessaClient>

export const guestReaches = (options: GuestReachOptions): GuestReaches<NessaClient> =>
  reachesThrough(options, NessaClient.connect)

export const guestReachPorts = (
  options: GuestReachOptions,
): GuestReachPorts<NessaClient> => portsThrough(options, NessaClient.connect)
