import type { RpcRequester } from "../ports/session-port.js"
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
    list: async () =>
      (await session.request(ProductMethod.DevicesList, {})) as DevicesListResult,
  }
}
