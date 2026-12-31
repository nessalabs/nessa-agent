import { readPull } from "../conversation/adapters/gateway/pull-checks"
import type { ReadsPullChecks } from "../conversation"

type Connected = Parameters<typeof readPull>[0] & {
  readonly productSession: { readonly gatewayId: string }
}

export function panelPullPlace(
  connected: () => Connected | null,
): ReadsPullChecks["placeOf"] {
  let gateway = "none"
  const read: ReturnType<ReadsPullChecks["placeOf"]>["read"] = async (pull) => {
    const client = connected()
    if (!client) throw new Error("This window is not connected")
    return readPull(client, pull)
  }
  return () => {
    gateway = connected()?.productSession.gatewayId ?? gateway
    return { gateway, read }
  }
}
