import {
  ProductMethod,
  type UsageSummaryParams,
  type UsageSummaryResult,
} from "../generated/product.js"
import type { RpcRequester } from "../ports/session-port.js"

/**
 * What the organization spent on model requests and the work done in a window
 * of whole UTC days, for an organization admin: one row per organization,
 * team or person. A refusal reads through `budgetRefusal`.
 */
export type UsageApi = {
  /** One page of at most 1000 rows; pass the answer's `next` as `cursor` for the rest. */
  summary(params: UsageSummaryParams): Promise<UsageSummaryResult>
}

export function createUsageApi(session: RpcRequester): UsageApi {
  return {
    summary: async (params) =>
      (await session.request(ProductMethod.UsageSummary, params)) as UsageSummaryResult,
  }
}
