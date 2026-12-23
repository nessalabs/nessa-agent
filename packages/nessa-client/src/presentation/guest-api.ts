import { refusalAmong } from "../application/refusal-code.js"
import type { RpcRequester } from "../ports/session-port.js"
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

export const guestDialRefusal = refusalAmong(GuestDialErrorCode)
