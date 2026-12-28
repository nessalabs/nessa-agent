import type { GuestReaches } from "../application/guest-reach.js"
import {
  visitorReaches as reachesThrough,
  type VisitorReachOptions,
} from "../presentation/visitor-reach.js"
import { newWindowKey } from "../transport/window-key.js"
import { connectWindow, type WindowClient } from "./connected-client.js"

export const visitorReaches = (
  options: Omit<VisitorReachOptions<WindowClient>, "key">,
): GuestReaches<WindowClient> =>
  reachesThrough({ ...options, key: newWindowKey }, connectWindow)
