import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  OrgErrorCode,
  OrgLinkErrorCode,
  ProductMethod,
  type OrgAttestGatewayParams,
  type OrgAttestSessionParams,
  type OrgGatewayProofParams,
  type OrgGatewayProofResult,
  type OrgKeysResult,
  type OrgLinkParams,
  type OrgLinkStatusResult,
  type OrgStatementResult,
  type OrgUnlinkResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** The caller's organization as its gateway vouches for it: its keys, gateway registrations and guest sessions. */
export type OrgApi = {
  keys(): Promise<OrgKeysResult>
  attestGateway(params: OrgAttestGatewayParams): Promise<OrgStatementResult>
  attestSession(params: OrgAttestSessionParams): Promise<OrgStatementResult>
  gatewayProof(params: OrgGatewayProofParams): Promise<OrgGatewayProofResult>
  link(params: OrgLinkParams): Promise<OrgLinkStatusResult>
  unlink(): Promise<OrgUnlinkResult>
  linkStatus(): Promise<OrgLinkStatusResult>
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
    gatewayProof: async (params) =>
      (await session.request(
        ProductMethod.OrgGatewayProof,
        params,
      )) as OrgGatewayProofResult,
    link: async (params) =>
      (await session.request(ProductMethod.OrgLink, params)) as OrgLinkStatusResult,
    unlink: async () =>
      (await session.request(ProductMethod.OrgUnlink, {})) as OrgUnlinkResult,
    linkStatus: async () =>
      (await session.request(ProductMethod.OrgLinkStatus, {})) as OrgLinkStatusResult,
  }
}

const refusals = new Set<string>(Object.values(OrgErrorCode))

/** The typed reason an org or offer call was refused, when it was one this build knows. */
export function orgRefusal(error: unknown): OrgErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as OrgErrorCode)
    : undefined
}

const linkRefusals = new Set<string>(Object.values(OrgLinkErrorCode))

/** The typed reason an org link call was refused, when it was one this build knows. */
export function orgLinkRefusal(error: unknown): OrgLinkErrorCode | undefined {
  return error instanceof NessaRpcError && linkRefusals.has(error.code)
    ? (error.code as OrgLinkErrorCode)
    : undefined
}
