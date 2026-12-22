import { useRef, useState } from "react"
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
import { followUpWaiting, retriedFollowUp } from "../../model/follow-up"

export interface FollowUp {
  readonly busy: boolean
  readonly queued: boolean
  readonly failed: "gone" | "unconfirmed" | "refused" | undefined
  readonly send: (text: string) => Promise<boolean>
}

export function useFollowUp(sessionId: string, askId: string): FollowUp {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const [sending, setSending] = useState(false)
  const [failed, setFailed] = useState<FollowUp["failed"]>()
  const last = useRef<{ readonly id: string; readonly text: string }>(undefined)
  const delivery = useWorkspaceSelector((state) =>
    followUpWaiting(selectOutbox(state, sessionId), askId),
  )
  const send = async (text: string) => {
    if (sending || delivery === "waiting" || delivery === "sending") return false
    const state = store.getState()
    if (!selectSession(state, sessionId)) {
      setFailed("gone")
      return false
    }
    setFailed(undefined)
    const again = retriedFollowUp({
      outbox: selectOutbox(state, sessionId),
      delivered: selectTranscript(state, sessionId)?.messages ?? [],
      last: last.current,
      askId,
      text,
    })
    if (again?.delivered) return true
    const messageId = again?.id ?? crypto.randomUUID()
    last.current = { id: messageId, text }
    setSending(true)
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
    setSending(false)
    if (outcome === "sent" || outcome === "waiting") return true
    setFailed(
      outcome === "stale" ? "gone" : outcome === "unknown" ? "unconfirmed" : "refused",
    )
    return false
  }
  return {
    busy: sending || delivery === "waiting" || delivery === "sending",
    queued: delivery === "waiting",
    failed: sending
      ? undefined
      : (failed ?? (delivery === "failed" ? "unconfirmed" : undefined)),
    send,
  }
}
