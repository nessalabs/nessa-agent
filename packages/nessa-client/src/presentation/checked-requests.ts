import type { RpcRequester } from "../application/session-port.js"
import { checkedAnswer } from "../protocol/product-shape.js"

/**
 * `session`, with every answer checked against the result its method declares
 * in the product schema before the caller reads it. Each API reads answers
 * only through this, so its own validator is left with what the schema cannot
 * say (an echoed request id, a cross-field rule), never the answer's keys.
 */
export function checkedRequests(session: RpcRequester): RpcRequester {
  return {
    request: async (method, params, deadline?) =>
      checkedAnswer(
        method,
        await (deadline === undefined
          ? session.request(method, params)
          : session.request(method, params, deadline)),
      ),
  }
}
