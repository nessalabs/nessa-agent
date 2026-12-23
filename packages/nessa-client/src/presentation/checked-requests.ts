import type { RpcRequester } from "../ports/session-port.js"
import { longestWait } from "../domain/method-waits.js"
import { checkedAnswer } from "../protocol/answer-rules.js"

/**
 * `session`, with every answer checked before the caller reads it: against the
 * result its method declares in the product schema, then against the method's
 * rule for what the schema cannot say (an echoed request id, fields that must
 * agree). Each API reads answers only through this.
 */
export function checkedRequests(session: RpcRequester): RpcRequester {
  return {
    request: async (method, params, deadline?) => {
      const sent = { ...(params as object) }
      const atLeastMs = deadline?.atLeastMs ?? longestWait(method, params)
      return checkedAnswer(
        method,
        await (atLeastMs === undefined
          ? session.request(method, params)
          : session.request(method, params, { atLeastMs })),
        sent,
      )
    },
  }
}
