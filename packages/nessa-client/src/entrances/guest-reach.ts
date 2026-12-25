import type { GuestReaches } from "../application/guest-reach.js"
import {
  guestReaches as reachesThrough,
  type GuestReachOptions,
} from "../presentation/guest-reach.js"
import { connectWindow, type WindowClient } from "./connected-client.js"

export const guestReaches = (
  options: GuestReachOptions<WindowClient>,
): GuestReaches<WindowClient> => reachesThrough(options, connectWindow)
