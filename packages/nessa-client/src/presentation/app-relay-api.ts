import type { RequestDeadline, RpcRequester } from "../ports/session-port.js"
import type { Connection } from "../ports/connection.js"
import { ProductEvent } from "../generated/product.js"
import { checkedRequests, type ReadAnswer } from "./checked-requests.js"

export interface AppFollowTold {
  readonly ended: boolean
  readonly payload: { readonly followId: string }
}

export interface AppRelayApi {
  call(method: string, params: unknown, deadline?: RequestDeadline): Promise<unknown>
  onFollowTold(handler: (told: AppFollowTold) => void): () => void
}

const isTold = (payload: unknown): payload is AppFollowTold["payload"] =>
  typeof (payload as { followId?: unknown } | null | undefined)?.followId === "string"

export function createAppRelayApi(
  port: RpcRequester & Pick<Connection, "onEvent">,
  readAnswer: ReadAnswer,
): AppRelayApi {
  const session = checkedRequests(port, readAnswer)
  return {
    call: (method, params, deadline) => session.request(method, params, deadline),
    onFollowTold: (handler) => {
      const hear = (event: string, ended: boolean) =>
        port.onEvent(event, (payload) => {
          if (isTold(payload)) handler({ ended, payload })
        })
      const leave = [
        hear(ProductEvent.FollowsChanged, false),
        hear(ProductEvent.FollowsEnded, true),
      ]
      return () => leave.forEach((each) => each())
    },
  }
}
