import type { RpcRequester } from "../ports/session-port.js"
import { longestWait, ordinaryWaitMs } from "../domain/method-waits.js"

export type ReadAnswer = (method: string, answer: unknown, sent: unknown) => unknown

export function checkedRequests(
  session: RpcRequester,
  readAnswer: ReadAnswer,
): RpcRequester {
  return {
    request: async (method, params, deadline?) => {
      const sent = { ...(params as object) }
      const atLeastMs = deadline?.atLeastMs ?? longestWait(method, params)
      return readAnswer(
        method,
        await (atLeastMs === undefined || atLeastMs <= ordinaryWaitMs
          ? session.request(method, params)
          : session.request(method, params, { atLeastMs })),
        sent,
      )
    },
  }
}
