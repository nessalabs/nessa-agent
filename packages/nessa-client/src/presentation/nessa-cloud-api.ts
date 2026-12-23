import { failedRun } from "../application/failed-run.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { RpcRequester } from "../ports/session-port.js"
import {
  CloudUsageErrorCode,
  NessaCloudErrorCode,
  ProductMethod,
  type CloudUsage,
  type NessaCloudProvider,
  type NessaCloudSignInParams,
  type NessaCloudStatus,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type NessaCloudApi = {
  /** Read saved Nessa Cloud account status without exposing tokens. */
  status(): Promise<NessaCloudStatus>
  /** Begin a Nessa Cloud sign-in on a local loopback callback, ending any earlier attempt. */
  signIn(params?: NessaCloudSignInParams): Promise<NessaCloudStatus>
  /** Stop waiting for an active browser sign-in without saving anything. */
  cancelSignIn(): Promise<NessaCloudStatus>
  /** Forget the saved Nessa Cloud connection from the encrypted vault. */
  disconnect(): Promise<NessaCloudStatus>
  usage(): Promise<CloudUsage>
}

export class NessaCloudAccountError extends Error {
  readonly refusal: NessaCloudErrorCode | undefined
  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(NessaCloudErrorCode).find((entry) => entry === code)
    super(
      refusal ? `Nessa Cloud operation refused (${refusal})` : "Nessa Cloud unavailable",
    )
    this.name = "NessaCloudAccountError"
    this.refusal = refusal
    this.runId = failedRun(cause)
  }
}

export class NessaCloudUsageError extends Error {
  readonly refusal: CloudUsageErrorCode | undefined
  readonly runId: string | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(CloudUsageErrorCode).find((entry) => entry === code)
    super(
      refusal
        ? `Nessa Cloud usage refused (${refusal})`
        : "Nessa Cloud usage unavailable",
    )
    this.name = "NessaCloudUsageError"
    this.refusal = refusal
    this.runId = failedRun(cause)
  }
}

export function createNessaCloudApi(port: RpcRequester): NessaCloudApi {
  const session = checkedRequests(port)
  const call = async <T = NessaCloudStatus>(
    method: string,
    params: Record<string, unknown>,
  ): Promise<T> => {
    try {
      return (await session.request(method, params)) as T
    } catch (cause) {
      throw new NessaCloudAccountError(cause)
    }
  }
  return {
    status: () => call(ProductMethod.NessaCloudStatus, {}),
    signIn: (params) => {
      const payload: { provider?: NessaCloudProvider } = {}
      if (params?.provider !== undefined) payload.provider = params.provider
      return call(ProductMethod.NessaCloudSignIn, payload)
    },
    cancelSignIn: () => call(ProductMethod.NessaCloudCancelSignIn, {}),
    disconnect: () => call(ProductMethod.NessaCloudDisconnect, {}),
    usage: async () => {
      try {
        return (await session.request(ProductMethod.NessaCloudUsage, {})) as CloudUsage
      } catch (cause) {
        throw new NessaCloudUsageError(cause)
      }
    },
  }
}
