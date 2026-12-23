import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  NessaCloudHooksErrorCode,
  ProductMethod,
  type NessaCloudDeadLettersResult,
  type NessaCloudDismissDeadLetterParams,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
  type NessaCloudHookRevokeParams,
  type NessaCloudHooksListResult,
  type NessaCloudHooksQuotaResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type NessaCloudHooksApi = {
  /** List encrypted incoming webhooks and the inbox stream lifecycle state without exposing secrets. */
  list(): Promise<NessaCloudHooksListResult>
  /** Register an encrypted incoming webhook bound to a target conversation, returning its signing secret once. */
  create(params: NessaCloudHookCreateParams): Promise<NessaCloudHookCreateResult>
  /** Revoke an encrypted incoming webhook remotely and delete its local vault binding. */
  revoke(params: NessaCloudHookRevokeParams): Promise<NessaCloudHooksListResult>
  /** Read account-wide webhook ingest, egress, and offline queue quota usage. */
  quota(): Promise<NessaCloudHooksQuotaResult>
  /** List bounded recent local dead-letter rejections. */
  deadLetters(): Promise<NessaCloudDeadLettersResult>
  /** Dismiss one local dead-letter entry by identifier. */
  dismissDeadLetter(
    params: NessaCloudDismissDeadLetterParams,
  ): Promise<NessaCloudDeadLettersResult>
}

export class NessaCloudHooksError extends Error {
  readonly refusal: NessaCloudHooksErrorCode | undefined
  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(NessaCloudHooksErrorCode).find(
      (entry) => entry === code,
    )
    super(
      refusal
        ? `Nessa Cloud webhooks operation refused (${refusal})`
        : "Nessa Cloud webhooks unavailable",
    )
    this.name = "NessaCloudHooksError"
    this.refusal = refusal
    this.runId = failedRun(cause)
  }
}

export function createNessaCloudHooksApi(port: RpcRequester): NessaCloudHooksApi {
  const session = checkedRequests(port)
  const call = async <T>(method: string, params: Record<string, unknown>): Promise<T> => {
    try {
      return (await session.request(method, params)) as T
    } catch (cause) {
      throw new NessaCloudHooksError(cause)
    }
  }
  return {
    list: () => call(ProductMethod.NessaCloudHooksList, {}),
    create: (params) =>
      call(ProductMethod.NessaCloudHooksCreate, {
        label: params.label,
        provider: params.provider,
        conversationId: params.conversationId,
      }),
    revoke: (params) =>
      call(ProductMethod.NessaCloudHooksRevoke, { hookId: params.hookId }),
    quota: () => call(ProductMethod.NessaCloudHooksQuota, {}),
    deadLetters: () => call(ProductMethod.NessaCloudHooksDeadLetters, {}),
    dismissDeadLetter: (params) =>
      call(ProductMethod.NessaCloudHooksDismissDeadLetter, { id: params.id }),
  }
}
