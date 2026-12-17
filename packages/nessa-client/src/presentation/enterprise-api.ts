import type { RpcRequester } from "../application/session-port.js"
import { ProductMethod, type EnterpriseStatusResult } from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type EnterpriseApi = {
  status(): Promise<EnterpriseStatusResult>
}

export function createEnterpriseApi(port: RpcRequester): EnterpriseApi {
  const session = checkedRequests(port)
  return {
    status: async () =>
      (await session.request(
        ProductMethod.EnterpriseStatus,
        {},
      )) as EnterpriseStatusResult,
  }
}
