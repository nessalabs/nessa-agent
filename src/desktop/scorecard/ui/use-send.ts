import { useCallback, useEffect, useReducer, useRef } from "react"
import { unanswered, type Answer } from "../application/ports"
import type { SteerSend } from "../model/scorecard"
import { notSending, requestIdFor, stepSend, type Sending } from "../model/send"

export interface Sender extends Pick<Sending, "state" | "refused"> {
  readonly open: () => void
  readonly cancel: () => void
  readonly send: (send: Omit<SteerSend, "requestId">) => void
}

export function useSend(
  onSend: (send: SteerSend) => Promise<Answer<{ readonly sessionId: string }>>,
  onStarted: (sessionId: string) => void,
): Sender {
  const [sending, dispatch] = useReducer(stepSend, notSending)
  const isHere = useRef(true)
  useEffect(() => {
    isHere.current = true
    return () => {
      isHere.current = false
    }
  }, [])
  return {
    state: sending.state,
    refused: sending.refused,
    open: useCallback(() => dispatch({ kind: "opened" }), []),
    cancel: useCallback(() => dispatch({ kind: "cancelled" }), []),
    send: (send) => {
      if (sending.state !== "writing") return
      const content = JSON.stringify(send)
      const requestId = requestIdFor(sending, content, crypto.randomUUID())
      dispatch({ kind: "sent", content, newId: requestId })
      void onSend({ ...send, requestId })
        .catch(() => unanswered)
        .then((answer) => {
          if (!isHere.current) return
          dispatch(
            answer.ok
              ? { kind: "started", requestId }
              : { kind: "refused", requestId, why: answer.why },
          )
          if (answer.ok) onStarted(answer.value.sessionId)
        })
    },
  }
}
