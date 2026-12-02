import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  type ChangesFileParams,
  type ChangesFileResult,
  type ChangesGuideReadResult,
  type ChangesGuideSetParams,
  type ChangesGuideSetResult,
  type ChangesReadParams,
  type ChangesReadResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * What changed in the git repository that holds a conversation's folder, read
 * without writing into it, and the guide kept for it (owner only). Refusals
 * reject with `NessaRpcError` carrying a `ChangesErrorCode`.
 */
export type ChangesApi = {
  /** A fresh listing's first page, or with `page` a page of a kept listing. */
  read(params: ChangesReadParams): Promise<ChangesReadResult>
  /** One range of one side of a row of a kept listing, as base64. */
  file(params: ChangesFileParams): Promise<ChangesFileResult>
  /** The repository's root and the guide kept for it, if any. */
  guideRead(params: { conversationId: string }): Promise<ChangesGuideReadResult>
  /** Check a guide against a fresh listing and keep it for the root. */
  guideSet(params: ChangesGuideSetParams): Promise<ChangesGuideSetResult>
}

export function createChangesApi(port: RpcRequester): ChangesApi {
  const session = checkedRequests(port)
  return {
    read: async (params) =>
      changesReadResult(await session.request(ProductMethod.ChangesRead, params)),
    file: async (params) =>
      (await session.request(ProductMethod.ChangesFile, params)) as ChangesFileResult,
    guideRead: async (params) =>
      (await session.request(
        ProductMethod.ChangesGuideRead,
        params,
      )) as ChangesGuideReadResult,
    guideSet: async (params) => {
      const answer = (await session.request(
        ProductMethod.ChangesGuideSet,
        params,
      )) as ChangesGuideSetResult
      return { root: answer.root, version: answer.version }
    },
  }
}

/** What the schema cannot say about a page: the next one starts after it. */
function changesReadResult(value: unknown): ChangesReadResult {
  const answer = value as ChangesReadResult
  if (
    answer.next !== undefined &&
    answer.offset !== undefined &&
    answer.next <= answer.offset
  )
    throw new TypeError("Invalid changes.read answer")
  return answer
}
