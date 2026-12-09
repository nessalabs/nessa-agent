import { NessaRpcError } from "../application/rpc-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  NessaCloudErrorCode,
  ProductMethod,
  type NessaCloudAccount,
  type NessaCloudProvider,
  type NessaCloudSignInParams,
  type NessaCloudSignInState,
  type NessaCloudStatus,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

export type NessaCloudApi = {
  status(): Promise<NessaCloudStatus>
  signIn(params?: NessaCloudSignInParams): Promise<NessaCloudStatus>
  cancelSignIn(): Promise<NessaCloudStatus>
  disconnect(): Promise<NessaCloudStatus>
}

const PROVIDERS = new Set<string>(["google", "apple", "github", "email"])
const TIERS = new Set<string>(["free", "pro", "max", "custom"])

function validAccount(account: NessaCloudAccount | undefined): boolean {
  if (!account || typeof account !== "object") return false
  if (
    !Object.hasOwn(account, "userId") ||
    typeof account.userId !== "string" ||
    account.userId.length === 0
  )
    return false
  if (!Object.hasOwn(account, "tier") || !TIERS.has(account.tier)) return false
  if (
    !Object.hasOwn(account, "expiresAt") ||
    typeof account.expiresAt !== "number" ||
    !Number.isInteger(account.expiresAt) ||
    account.expiresAt < 0
  )
    return false
  if (
    account.username !== undefined &&
    (typeof account.username !== "string" || account.username.length === 0)
  )
    return false
  if (
    account.email !== undefined &&
    (typeof account.email !== "string" || account.email.length === 0)
  )
    return false
  return true
}

function validSignIn(signIn: NessaCloudSignInState): boolean {
  if (!signIn || typeof signIn !== "object" || !Object.hasOwn(signIn, "state"))
    return false
  if (signIn.state === "failed") {
    return (
      typeof signIn.cause === "string" &&
      signIn.cause.length > 0 &&
      signIn.url === undefined &&
      signIn.provider === undefined
    )
  }
  if (signIn.state !== "waiting") return false
  if (signIn.cause !== undefined) return false
  if (
    signIn.provider !== undefined &&
    (typeof signIn.provider !== "string" || !PROVIDERS.has(signIn.provider))
  )
    return false
  const url = signIn.url ?? ""
  const parsed = URL.canParse(url) ? new URL(url) : null
  return parsed !== null && (parsed.protocol === "https:" || parsed.protocol === "http:")
}

function decodeStatus(value: unknown): NessaCloudStatus {
  if (!value || typeof value !== "object" || !Object.hasOwn(value, "state")) {
    throw new TypeError("Invalid Nessa Cloud status")
  }
  const status = value as NessaCloudStatus
  const connected = status.state === "connected"
  if (
    (status.state !== "locked" &&
      status.state !== "disconnected" &&
      status.state !== "connected") ||
    connected !== (status.account !== undefined) ||
    (connected && !validAccount(status.account)) ||
    (status.state === "locked" && status.signIn !== undefined) ||
    (status.signIn !== undefined && !validSignIn(status.signIn))
  ) {
    throw new TypeError("Invalid Nessa Cloud status")
  }
  return status
}

export class NessaCloudAccountError extends Error {
  readonly refusal: NessaCloudErrorCode | undefined

  constructor(cause: unknown) {
    const code = cause instanceof NessaRpcError ? cause.code : undefined
    const refusal = Object.values(NessaCloudErrorCode).find((entry) => entry === code)
    super(
      refusal ? `Nessa Cloud operation refused (${refusal})` : "Nessa Cloud unavailable",
    )
    this.name = "NessaCloudAccountError"
    this.refusal = refusal
  }
}

export function createNessaCloudApi(port: RpcRequester): NessaCloudApi {
  const session = checkedRequests(port)
  const call = async <T>(
    method: string,
    params: Record<string, unknown>,
    decode: (value: unknown) => T,
  ): Promise<T> => {
    try {
      return decode(await session.request(method, params))
    } catch (cause) {
      throw new NessaCloudAccountError(cause)
    }
  }
  return {
    status: () => call(ProductMethod.NessaCloudStatus, {}, decodeStatus),
    signIn: (params) => {
      const payload: { provider?: NessaCloudProvider } = {}
      if (params?.provider !== undefined) payload.provider = params.provider
      return call(ProductMethod.NessaCloudSignIn, payload, decodeStatus)
    },
    cancelSignIn: () => call(ProductMethod.NessaCloudCancelSignIn, {}, decodeStatus),
    disconnect: () => call(ProductMethod.NessaCloudDisconnect, {}, decodeStatus),
  }
}
