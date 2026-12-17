import type { RpcRequester } from "../application/session-port.js"
import {
  EnterpriseErrorCode,
  ProductMethod,
  type EnterpriseLeaveResult,
  type EnterpriseStatusResult,
  type OrgPolicyGetResult,
  type OrgPolicySetParams,
  type OrgPolicySetResult,
} from "../generated/product.js"
import { NessaRpcError } from "../application/rpc-error.js"
import { checkedRequests } from "./checked-requests.js"

export type EnterpriseApi = {
  status(): Promise<EnterpriseStatusResult>
  leave(): Promise<EnterpriseLeaveResult>
  policy(): Promise<OrgPolicyGetResult>
  setPolicy(params: OrgPolicySetParams): Promise<OrgPolicySetResult>
}

export function createEnterpriseApi(port: RpcRequester): EnterpriseApi {
  const session = checkedRequests(port)
  return {
    status: async () =>
      (await session.request(
        ProductMethod.EnterpriseStatus,
        {},
      )) as EnterpriseStatusResult,
    leave: async () =>
      (await session.request(ProductMethod.EnterpriseLeave, {})) as EnterpriseLeaveResult,
    policy: async () =>
      (await session.request(ProductMethod.OrgPolicyGet, {})) as OrgPolicyGetResult,
    setPolicy: async (params) =>
      (await session.request(ProductMethod.OrgPolicySet, params)) as OrgPolicySetResult,
  }
}

const refusals = new Set<string>(Object.values(EnterpriseErrorCode))

export function enterpriseRefusal(error: unknown): EnterpriseErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as EnterpriseErrorCode)
    : undefined
}
