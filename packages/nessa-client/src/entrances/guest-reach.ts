import type { GuestReachPorts, GuestReaches } from "../application/guest-reach.js"
import {
  guestReachPorts as portsOver,
  guestReaches as reachesOver,
  type GuestReachOptions as OptionsOver,
} from "../presentation/guest-reach.js"
import { NessaClient } from "./nessa-client.js"

export type GuestReachOptions = OptionsOver<NessaClient>

export const guestReaches = (options: GuestReachOptions): GuestReaches<NessaClient> =>
  reachesOver(options, NessaClient.connect)

export const guestReachPorts = (
  options: GuestReachOptions,
): GuestReachPorts<NessaClient> => portsOver(options, NessaClient.connect)
