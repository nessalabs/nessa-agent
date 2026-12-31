import { useCallback, useEffect, useMemo, useReducer, useRef } from "react"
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
  const now = useRef({ onSend, onStarted })
  useEffect(() => {
    now.current = { onSend, onStarted }
  }, [onSend, onStarted])
  const send = useCallback<Sender["send"]>(
    (content) => {
      if (sending.state !== "writing") return
      const key = JSON.stringify(content)
      const requestId = requestIdFor(sending, key, crypto.randomUUID())
      dispatch({ kind: "sent", content: key, newId: requestId })
      void now.current
        .onSend({ ...content, requestId })
        .catch(() => unanswered)
        .then((answer) => {
          if (!isHere.current) return
          dispatch(
            answer.ok
              ? { kind: "started", requestId }
              : { kind: "refused", requestId, why: answer.why },
          )
          if (answer.ok) now.current.onStarted(answer.value.sessionId)
        })
    },
    [sending],
  )
  const { state, refused } = sending
  const open = useCallback(() => dispatch({ kind: "opened" }), [])
  const cancel = useCallback(() => dispatch({ kind: "cancelled" }), [])
  return useMemo(
    () => ({
      state,
      refused,
      open,
      cancel,
      send,
    }),
    [state, refused, open, cancel, send],
  )
}
