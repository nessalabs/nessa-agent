import type { RpcRequester } from "../application/session-port.js"
import {
  EnterpriseErrorCode,
  ProductMethod,
  type EnterpriseStatusResult,
} from "../generated/product.js"
import { NessaRpcError } from "../application/rpc-error.js"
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

const refusals = new Set<string>(Object.values(EnterpriseErrorCode))

export function enterpriseRefusal(error: unknown): EnterpriseErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as EnterpriseErrorCode)
    : undefined
}
