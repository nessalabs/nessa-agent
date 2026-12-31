import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { unanswered, type ScorecardSource } from "../application/ports"
import { keepUnanswered, unansweredOf } from "../application/unanswered-sends"
import type { SteerSend } from "../model/scorecard"
import {
  reopened,
  requestIdFor,
  sentAs,
  stepSend,
  type SendEvent,
  type Sending,
} from "../model/send"

export interface Sender extends Pick<Sending, "state" | "refused"> {
  readonly open: () => void
  readonly cancel: () => void
  readonly send: (send: Omit<SteerSend, "requestId">) => void
}

export function useSend(
  source: ScorecardSource,
  sessionId: string,
  onStarted: (sessionId: string) => void,
): Sender {
  const [sending, setSending] = useState(() => reopened(unansweredOf(source, sessionId)))
  const latest = useRef(sending)
  const step = useCallback(
    (event: SendEvent) => {
      latest.current = stepSend(latest.current, event)
      keepUnanswered(source, sessionId, latest.current.unanswered)
      setSending(latest.current)
    },
    [source, sessionId],
  )
  const isHere = useRef(true)
  useEffect(() => {
    isHere.current = true
    return () => {
      isHere.current = false
    }
  }, [])
  const started = useRef(onStarted)
  useEffect(() => {
    started.current = onStarted
  }, [onStarted])
  const send = useCallback<Sender["send"]>(
    (content) => {
      if (latest.current.state !== "writing") return
      const key = sentAs(content)
      const requestId = requestIdFor(latest.current, key, crypto.randomUUID())
      step({ kind: "sent", content: key, newId: requestId })
      void source
        .send(sessionId, { ...content, requestId })
        .catch(() => unanswered)
        .then((answer) => {
          if (!isHere.current) return
          step(
            answer.ok
              ? { kind: "started", requestId }
              : { kind: "refused", requestId, why: answer.why },
          )
          if (answer.ok) started.current(answer.value.sessionId)
        })
    },
    [source, sessionId, step],
  )
  const { state, refused } = sending
  const open = useCallback(() => step({ kind: "opened" }), [step])
  const cancel = useCallback(() => step({ kind: "cancelled" }), [step])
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
