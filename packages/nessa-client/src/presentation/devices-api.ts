import type { RpcRequester } from "../application/session-port.js"
import { ProductMethod, type DevicesListResult } from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The gateway's own machine. Every gateway runs only its own agents
 * (ADR 1417): another computer runs a gateway of its own, so there are no
 * workers, SSH hosts or pool to list.
 */
export type DevicesApi = {
  /**
   * The gateway's own machine (absent when it cannot be read) and where its
   * native listener is bound. Figures are a snapshot; read again to follow
   * them.
   */
  list(): Promise<DevicesListResult>
}

export function createDevicesApi(port: RpcRequester): DevicesApi {
  const session = checkedRequests(port)
  return {
    list: async () => devicesList(await session.request(ProductMethod.DevicesList, {})),
  }
}

/** What the schema cannot say about a machine: nothing uses more than it has. */
function devicesList(value: unknown): DevicesListResult {
  const answer = value as DevicesListResult
  const hub = answer.hub
  if (
    hub &&
    (hub.memoryUsedBytes > hub.memoryTotalBytes ||
      hub.diskUsedBytes > hub.diskTotalBytes ||
      (hub.disks ?? []).some((disk) => disk.usedBytes > disk.totalBytes))
  )
    throw new TypeError("Invalid devices list")
  return answer
}
