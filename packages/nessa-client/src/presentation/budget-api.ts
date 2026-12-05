import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  BudgetErrorCode,
  ProductMethod,
  type BudgetChangeResult,
  type BudgetListResult,
  type BudgetPeriod,
  type BudgetScopeRef,
  type ModelUsageListParams,
  type ModelUsageListResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/**
 * The organization's cost limits and model usage ledger, for an organization
 * admin. Every change names the `revision` the caller last read and a
 * `requestId` kept for its retries; a change from any other revision is
 * refused `revision_conflict` and nothing changes.
 */
export type BudgetApi = {
  list(): Promise<BudgetListResult>
  set(
    requestId: string,
    revision: number,
    scope: BudgetScopeRef,
    period: BudgetPeriod,
    limitMicros: number,
  ): Promise<BudgetChangeResult>
  remove(
    requestId: string,
    revision: number,
    scope: BudgetScopeRef,
    period: BudgetPeriod,
  ): Promise<BudgetChangeResult>
  usage(params?: ModelUsageListParams): Promise<ModelUsageListResult>
}

export function createBudgetApi(port: RpcRequester): BudgetApi {
  const session = checkedRequests(port)
  return {
    list: async () =>
      (await session.request(ProductMethod.BudgetList, {})) as BudgetListResult,
    set: async (requestId, revision, scope, period, limitMicros) =>
      (await session.request(ProductMethod.BudgetSet, {
        requestId,
        revision,
        scope,
        period,
        limitMicros,
      })) as BudgetChangeResult,
    remove: async (requestId, revision, scope, period) =>
      (await session.request(ProductMethod.BudgetRemove, {
        requestId,
        revision,
        scope,
        period,
      })) as BudgetChangeResult,
    usage: async (params = {}) =>
      (await session.request(
        ProductMethod.ModelUsageList,
        params,
      )) as ModelUsageListResult,
  }
}

const refusals = new Set<string>(Object.values(BudgetErrorCode))

/** The typed reason a budget or usage call was refused, when this build knows it. */
export function budgetRefusal(error: unknown): BudgetErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as BudgetErrorCode)
    : undefined
}
