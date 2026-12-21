import type { RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

export interface AppRelayApi {
  call(method: string, params: unknown): Promise<unknown>
}

export function createAppRelayApi(port: RpcRequester): AppRelayApi {
  const session = checkedRequests(port)
  return {
    call: (method, params) => session.request(method, params),
  }
}
