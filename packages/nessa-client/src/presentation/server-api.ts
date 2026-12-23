import type { HealthResult } from "../protocol/index.js"
import { Method } from "../generated/catalog.js"
import {
  ProductMethod,
  type ServerActivityResult,
  type ServerReachResult,
} from "../generated/product.js"
import { assertHealthResult } from "../protocol/validate.js"
import type { RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

/** Typed `server.*` RPC namespace on a connected client. */
export type ServerApi = {
  /** Read gateway health. Product sessions require current server.read authorization. */
  health: () => Promise<HealthResult>
  reach(): Promise<ServerReachResult>
  activity(): Promise<ServerActivityResult>
}

export function createServerApi(port: RpcRequester): ServerApi {
  const session = checkedRequests(port)
  return {
    health: async () =>
      assertHealthResult(await session.request(Method.ServerHealth, {})),
    reach: async () =>
      (await session.request(ProductMethod.ServerReach, {})) as ServerReachResult,
    activity: async () =>
      (await session.request(ProductMethod.ServerActivity, {})) as ServerActivityResult,
  }
}
