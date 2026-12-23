import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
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

function validHookUrl(url: string): boolean {
  const parsed = URL.canParse(url) ? new URL(url) : null
  return parsed !== null && (parsed.protocol === "https:" || parsed.protocol === "http:")
}

function decodeList(value: unknown): NessaCloudHooksListResult {
  const result = value as NessaCloudHooksListResult
  if (
    (result.state !== "connected" && result.hooks.length > 0) ||
    (result.state !== "connected" && result.streamState !== "idle") ||
    result.hooks.some((hook) => !validHookUrl(hook.url))
  ) {
    throw new TypeError("Invalid Nessa Cloud webhooks list")
  }
  return result
}

function decodeCreated(value: unknown): NessaCloudHookCreateResult {
  const result = value as NessaCloudHookCreateResult
  if (!validHookUrl(result.hook.url)) {
    throw new TypeError("Invalid Nessa Cloud webhook URL")
  }
  return result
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
  const call = async <T>(
    method: string,
    params: Record<string, unknown>,
    decode: (value: unknown) => T,
  ): Promise<T> => {
    try {
      return decode(await session.request(method, params))
    } catch (cause) {
      throw new NessaCloudHooksError(cause)
    }
  }
  return {
    list: () => call(ProductMethod.NessaCloudHooksList, {}, decodeList),
    create: (params) =>
      call(
        ProductMethod.NessaCloudHooksCreate,
        {
          label: params.label,
          provider: params.provider,
          conversationId: params.conversationId,
        },
        decodeCreated,
      ),
    revoke: (params) =>
      call(ProductMethod.NessaCloudHooksRevoke, { hookId: params.hookId }, decodeList),
    quota: () =>
      call(
        ProductMethod.NessaCloudHooksQuota,
        {},
        (value) => value as NessaCloudHooksQuotaResult,
      ),
    deadLetters: () =>
      call(
        ProductMethod.NessaCloudHooksDeadLetters,
        {},
        (value) => value as NessaCloudDeadLettersResult,
      ),
    dismissDeadLetter: (params) =>
      call(
        ProductMethod.NessaCloudHooksDismissDeadLetter,
        { id: params.id },
        (value) => value as NessaCloudDeadLettersResult,
      ),
  }
}
