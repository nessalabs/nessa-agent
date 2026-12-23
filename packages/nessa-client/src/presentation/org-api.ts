import { refusalAmong } from "../application/refusal-code.js"
import type { RpcRequester } from "../ports/session-port.js"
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

export const orgRefusal = refusalAmong(OrgErrorCode)

export const orgLinkRefusal = refusalAmong(OrgLinkErrorCode)
