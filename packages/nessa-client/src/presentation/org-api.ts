import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  OrgErrorCode,
  ProductMethod,
  type OrgAttestGatewayParams,
  type OrgAttestSessionParams,
  type OrgKeysResult,
  type OrgStatementResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** The caller's organization as its gateway vouches for it: its keys, gateway registrations and guest sessions. */
export type OrgApi = {
  keys(): Promise<OrgKeysResult>
  attestGateway(params: OrgAttestGatewayParams): Promise<OrgStatementResult>
  attestSession(params: OrgAttestSessionParams): Promise<OrgStatementResult>
}

export function createOrgApi(port: RpcRequester): OrgApi {
  const session = checkedRequests(port)
  return {
    keys: async () => (await session.request(ProductMethod.OrgKeys, {})) as OrgKeysResult,
    attestGateway: async (params) =>
      (await session.request(
        ProductMethod.OrgAttestGateway,
        params,
      )) as OrgStatementResult,
    attestSession: async (params) =>
      (await session.request(
        ProductMethod.OrgAttestSession,
        params,
      )) as OrgStatementResult,
  }
}

const refusals = new Set<string>(Object.values(OrgErrorCode))

/** The typed reason an org or offer call was refused, when it was one this build knows. */
export function orgRefusal(error: unknown): OrgErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as OrgErrorCode)
    : undefined
}
