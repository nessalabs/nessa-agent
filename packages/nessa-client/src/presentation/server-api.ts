import {
  ProductMethod,
  type ServerActivityResult,
  type ServerHealthResult,
  type ServerReachResult,
} from "../generated/product.js"
import type { RpcRequester } from "../ports/session-port.js"
import { checkedRequests } from "./checked-requests.js"

/** Typed `server.*` RPC namespace on a connected client. */
export type ServerApi = {
  health: () => Promise<ServerHealthResult>
  reach(): Promise<ServerReachResult>
  activity(): Promise<ServerActivityResult>
}

export function createServerApi(port: RpcRequester): ServerApi {
  const session = checkedRequests(port)
  return {
    health: async () =>
      (await session.request(ProductMethod.ServerHealth, {})) as ServerHealthResult,
    reach: async () =>
      (await session.request(ProductMethod.ServerReach, {})) as ServerReachResult,
    activity: async () =>
      (await session.request(ProductMethod.ServerActivity, {})) as ServerActivityResult,
  }
}
