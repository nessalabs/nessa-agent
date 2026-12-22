import { useState } from "react"
import { resendMessage, sendMessage } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  selectOutbox,
  selectSession,
  selectTranscript,
} from "../../adapters/store/selectors"
import {
  followUpDelivery,
  followUpProblem,
  retriedFollowUp,
  type FollowUpProblem,
} from "../../model/follow-up"

export interface FollowUp {
  readonly busy: boolean
  readonly queued: boolean
  readonly delivered: boolean
  readonly failed: FollowUpProblem | undefined
  readonly send: (text: string) => Promise<"delivered" | "queued" | undefined>
}

export function useFollowUp(sessionId: string, askId: string): FollowUp {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const [sending, setSending] = useState(false)
  const [problem, setProblem] = useState<FollowUpProblem>()
  const [last, setLast] = useState<{
    readonly id: string
    readonly text: string
    readonly sent: boolean
  }>()
  const delivery = useWorkspaceSelector((state) =>
    followUpDelivery(selectOutbox(state, sessionId), askId, last?.id),
  )
  const arrived = useWorkspaceSelector(
    (state) =>
      last !== undefined &&
      (selectTranscript(state, sessionId)?.messages ?? []).some(
        (message) => message.id === last.id,
      ),
  )
  const underWay = delivery?.state === "waiting" || delivery?.state === "sending"
  const send = async (text: string) => {
    if (sending || underWay) return undefined
    const state = store.getState()
    if (!selectSession(state, sessionId)) {
      setProblem("gone")
      return undefined
    }
    setProblem(undefined)
    const again = retriedFollowUp({
      outbox: selectOutbox(state, sessionId),
      delivered: selectTranscript(state, sessionId)?.messages ?? [],
      last,
      askId,
      text,
    })
    if (again?.delivered) return "delivered"
    const messageId = again?.id ?? crypto.randomUUID()
    setLast({ id: messageId, text, sent: false })
    setSending(true)
    try {
      const outcome = await dispatch(
        again
          ? resendMessage({ sessionId, messageId, initiator: "person" })
          : sendMessage({
              sessionId,
              text,
              messageId,
              followUpOf: askId,
              initiator: "person",
            }),
      )
      if (outcome === "waiting") return "queued"
      if (outcome === "sent") {
        setLast({ id: messageId, text, sent: true })
        return "delivered"
      }
      setProblem(
        outcome === "stale" ? "gone" : outcome === "unknown" ? "unconfirmed" : "refused",
      )
      return undefined
    } finally {
      setSending(false)
    }
  }
  return {
    busy: sending || underWay,
    queued: delivery?.state === "waiting",
    delivered: !underWay && (last?.sent === true || arrived),
    failed:
      sending || underWay
        ? undefined
        : delivery?.state === "failed"
          ? followUpProblem(delivery.reason)
          : problem,
    send,
  }
}
