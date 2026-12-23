import type { RpcRequester } from "../ports/session-port.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"
import { checkedAnswer } from "../protocol/answer-rules.js"

export function checkedRequests(session: RpcRequester): RpcRequester {
  return {
    request: async (method, params, deadline?) => {
      const sent = { ...(params as object) }
      const atLeastMs = deadline?.atLeastMs ?? longestWait(method, params)
      return checkedAnswer(
        method,
        await (atLeastMs === undefined || atLeastMs <= ordinaryWaitMs
          ? session.request(method, params)
          : session.request(method, params, { atLeastMs })),
        sent,
      )
    },
  }
}
