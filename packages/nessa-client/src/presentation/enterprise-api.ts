import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type EnterpriseLeaveResult,
  type EnterpriseStatusResult,
  type OrgPolicyGetResult,
  type OrgPolicySetParams,
  type OrgPolicySetResult,
} from "../generated/product.js"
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
      (await session.request(
        ProductMethod.EnterpriseLeave,
        {},
      )) as EnterpriseLeaveResult,
    policy: async () =>
      (await session.request(
        ProductMethod.OrgPolicyGet,
        {},
      )) as OrgPolicyGetResult,
    setPolicy: async (params) =>
      (await session.request(
        ProductMethod.OrgPolicySet,
        params,
      )) as OrgPolicySetResult,
  }
}
