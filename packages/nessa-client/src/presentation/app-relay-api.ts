import type { RequestDeadline, RpcRequester } from "../application/session-port.js"
import { checkedRequests } from "./checked-requests.js"

export interface AppRelayApi {
  call(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown>
}

export function createAppRelayApi(port: RpcRequester): AppRelayApi {
  const session = checkedRequests(port)
  return {
    call: (method, params, deadline) => session.request(method, params, deadline),
  }
}
