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
  type NessaCloudHookSetSigningSecretParams,
  type NessaCloudHooksListResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type NessaCloudHooksApi = {
  /** List webhook addresses and whether the gateway is listening, without any signing secret. */
  list(): Promise<NessaCloudHooksListResult>
  /** Make a webhook address for a chat. Its signing secret is returned here once, when the gateway made it. */
  create(params: NessaCloudHookCreateParams): Promise<NessaCloudHookCreateResult>
  /** Give the signing secret that the sending service made. No method returns it again. */
  setSigningSecret(
    params: NessaCloudHookSetSigningSecretParams,
  ): Promise<NessaCloudHooksListResult>
  /** Remove a webhook address. It leaves the list at once. */
  revoke(params: NessaCloudHookRevokeParams): Promise<NessaCloudHooksListResult>
  /** List the newest webhooks that were set aside. */
  deadLetters(): Promise<NessaCloudDeadLettersResult>
  /** Take one entry off that list. */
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
    setSigningSecret: (params) =>
      call(
        ProductMethod.NessaCloudHooksSetSigningSecret,
        { hookId: params.hookId, signingSecret: params.signingSecret },
        decodeList,
      ),
    revoke: (params) =>
      call(ProductMethod.NessaCloudHooksRevoke, { hookId: params.hookId }, decodeList),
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
