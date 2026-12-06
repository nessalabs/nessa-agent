import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  ModelAccountErrorCode,
  ProductMethod,
  type ModelAccountChangeResult,
  type ModelAccountView,
  type ModelProviderName,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * Which model providers a group (the root group is the organization) holds a
 * key for, for an organization admin. A key is sent once, probed with the
 * provider before it is saved, and never returned. Every change names the
 * `revision` the caller last read and a `requestId` kept for its retries.
 */
export type ModelAccountApi = {
  get(groupId: string): Promise<ModelAccountView>
  setKey(
    requestId: string,
    revision: number,
    groupId: string,
    provider: ModelProviderName,
    apiKey: string,
  ): Promise<ModelAccountChangeResult>
  clearKey(
    requestId: string,
    revision: number,
    groupId: string,
    provider: ModelProviderName,
  ): Promise<ModelAccountChangeResult>
}

export function createModelAccountApi(port: RpcRequester): ModelAccountApi {
  const session = checkedRequests(port)
  return {
    get: async (groupId) =>
      (await session.request(ProductMethod.ModelAccountGet, {
        groupId,
      })) as ModelAccountView,
    setKey: async (requestId, revision, groupId, provider, apiKey) =>
      (await session.request(ProductMethod.ModelAccountSetKey, {
        requestId,
        revision,
        groupId,
        provider,
        apiKey,
      })) as ModelAccountChangeResult,
    clearKey: async (requestId, revision, groupId, provider) =>
      (await session.request(ProductMethod.ModelAccountClearKey, {
        requestId,
        revision,
        groupId,
        provider,
      })) as ModelAccountChangeResult,
  }
}

const refusals = new Set<string>(Object.values(ModelAccountErrorCode))

/** The typed reason a model account call was refused, when this build knows it. */
export function modelAccountRefusal(error: unknown): ModelAccountErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as ModelAccountErrorCode)
    : undefined
}
