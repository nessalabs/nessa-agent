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
  type NessaCloudHookSetSigningSecretParams,
  type NessaCloudHooksListResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type NessaCloudHooksApi = {
  list(): Promise<NessaCloudHooksListResult>
  create(params: NessaCloudHookCreateParams): Promise<NessaCloudHookCreateResult>
  setSigningSecret(
    params: NessaCloudHookSetSigningSecretParams,
  ): Promise<NessaCloudHooksListResult>
  revoke(params: NessaCloudHookRevokeParams): Promise<NessaCloudHooksListResult>
  deadLetters(): Promise<NessaCloudDeadLettersResult>
  dismissDeadLetter(
    params: NessaCloudDismissDeadLetterParams,
  ): Promise<NessaCloudDeadLettersResult>
}

export class NessaCloudHooksError extends Error {
  readonly code: string | undefined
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
    this.code = code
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
    setSigningSecret: (params) =>
      call(ProductMethod.NessaCloudHooksSetSigningSecret, {
        hookId: params.hookId,
        signingSecret: params.signingSecret,
      }),
    revoke: (params) =>
      call(ProductMethod.NessaCloudHooksRevoke, { hookId: params.hookId }),
    deadLetters: () => call(ProductMethod.NessaCloudHooksDeadLetters, {}),
    dismissDeadLetter: (params) =>
      call(ProductMethod.NessaCloudHooksDismissDeadLetter, { id: params.id }),
  }
}
