import type { RpcRequester } from "../ports/session-port.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"
import { checkedAnswer } from "../protocol/product-shape.js"

/**
 * `session`, with every answer checked against the result its method declares
 * in the product schema before the caller reads it. Each API reads answers
 * only through this, so its own validator is left with what the schema cannot
 * say (an echoed request id, a cross-field rule), never the answer's keys.
 */
export function checkedRequests(session: RpcRequester): RpcRequester {
  return {
    request: async (method, params, deadline?) => {
      const atLeastMs = deadline?.atLeastMs ?? longestWait(method, params)
      return checkedAnswer(
        method,
        await (atLeastMs === undefined || atLeastMs <= ordinaryWaitMs
          ? session.request(method, params)
          : session.request(method, params, { atLeastMs })),
      )
    },
  }
}
