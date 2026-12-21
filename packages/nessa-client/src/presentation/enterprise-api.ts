import type { RpcRequester } from "../application/session-port.js"
import {
  EnterpriseErrorCode,
  ProductMethod,
  type DirectorySearchParams,
  type DirectorySearchResult,
  type DirectoryTeamsParams,
  type DirectoryTeamsResult,
  type EnterpriseInspectInviteResult,
  type EnterpriseJoinResult,
  type EnterpriseLeaveResult,
  type EnterpriseStatusResult,
  type EnterpriseTokenParams,
  type OrgPolicyGetResult,
  type OrgPolicySetParams,
  type OrgPolicySetResult,
} from "../generated/product.js"
import { NessaRpcError } from "../application/rpc-error.js"
import { checkedRequests } from "./checked-requests.js"

export type EnterpriseApi = {
  status(): Promise<EnterpriseStatusResult>
  inspectInvite(params: EnterpriseTokenParams): Promise<EnterpriseInspectInviteResult>
  join(params: EnterpriseTokenParams): Promise<EnterpriseJoinResult>
  leave(): Promise<EnterpriseLeaveResult>
  policy(): Promise<OrgPolicyGetResult>
  setPolicy(params: OrgPolicySetParams): Promise<OrgPolicySetResult>
  searchPeople(params: DirectorySearchParams): Promise<DirectorySearchResult>
  teams(params: DirectoryTeamsParams): Promise<DirectoryTeamsResult>
}

export function createEnterpriseApi(port: RpcRequester): EnterpriseApi {
  const session = checkedRequests(port)
  return {
    status: async () =>
      (await session.request(
        ProductMethod.EnterpriseStatus,
        {},
      )) as EnterpriseStatusResult,
    inspectInvite: async (params) =>
      (await session.request(
        ProductMethod.EnterpriseInspectInvite,
        params,
      )) as EnterpriseInspectInviteResult,
    join: async (params) =>
      (await session.request(
        ProductMethod.EnterpriseJoin,
        params,
      )) as EnterpriseJoinResult,
    leave: async () =>
      (await session.request(ProductMethod.EnterpriseLeave, {})) as EnterpriseLeaveResult,
    policy: async () =>
      (await session.request(ProductMethod.OrgPolicyGet, {})) as OrgPolicyGetResult,
    setPolicy: async (params) =>
      (await session.request(ProductMethod.OrgPolicySet, params)) as OrgPolicySetResult,
    searchPeople: async (params) =>
      (await session.request(
        ProductMethod.DirectorySearch,
        params,
      )) as DirectorySearchResult,
    teams: async (params) =>
      (await session.request(
        ProductMethod.DirectoryTeams,
        params,
      )) as DirectoryTeamsResult,
  }
}

const refusals = new Set<string>(Object.values(EnterpriseErrorCode))

export function enterpriseRefusal(error: unknown): EnterpriseErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as EnterpriseErrorCode)
    : undefined
}
