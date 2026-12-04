import type { RpcRequester } from "../application/session-port.js"
import { NessaRpcError } from "../application/rpc-error.js"
import {
  GuestDialErrorCode,
  ProductMethod,
  type GuestDialParams,
  type GuestDialResult,
  type GuestHangUpParams,
  type GuestKeyResult,
} from "../generated/product.js"
import { checkedRequests } from "./checked-requests.js"

/** This gateway's dials to teammates' personal gateways, for chats shared with the caller. */
export type GuestApi = {
  key(): Promise<GuestKeyResult>
  dial(params: GuestDialParams): Promise<GuestDialResult>
  hangUp(params: GuestHangUpParams): Promise<void>
}

export function createGuestApi(port: RpcRequester): GuestApi {
  const session = checkedRequests(port)
  return {
    key: async () =>
      (await session.request(ProductMethod.GuestKey, {})) as GuestKeyResult,
    dial: async (params) =>
      (await session.request(ProductMethod.GuestDial, params)) as GuestDialResult,
    hangUp: async (params) => {
      await session.request(ProductMethod.GuestHangUp, params)
    },
  }
}

const refusals = new Set<string>(Object.values(GuestDialErrorCode))

/** The typed reason a guest dial call was refused, when it was one this build knows. */
export function guestDialRefusal(error: unknown): GuestDialErrorCode | undefined {
  return error instanceof NessaRpcError && refusals.has(error.code)
    ? (error.code as GuestDialErrorCode)
    : undefined
}
