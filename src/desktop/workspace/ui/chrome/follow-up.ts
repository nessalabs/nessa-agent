import { useRef, useState } from "react"
import { resendMessage, sendMessage } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceStore } from "../../adapters/store/hooks"
import { selectOutbox, selectSession } from "../../adapters/store/selectors"
import { messageText } from "../../model/transcript"

export interface FollowUp {
  readonly busy: boolean
  readonly failed: "gone" | "unconfirmed" | "refused" | undefined
  readonly send: (text: string) => Promise<boolean>
}

export function useFollowUp(sessionId: string, askId: string): FollowUp {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState<FollowUp["failed"]>()
  const lastId = useRef<string>(undefined)
  const send = async (text: string) => {
    if (busy) return false
    if (!selectSession(store.getState(), sessionId)) {
      setFailed("gone")
      return false
    }
    setBusy(true)
    setFailed(undefined)
    const again = selectOutbox(store.getState(), sessionId).find(
      (row) =>
        row.id === lastId.current &&
        row.delivery?.state === "failed" &&
        messageText(row) === text,
    )
    const messageId = again?.id ?? crypto.randomUUID()
    lastId.current = messageId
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
    setBusy(false)
    if (outcome === "sent") return true
    setFailed(
      outcome === "stale" ? "gone" : outcome === "unknown" ? "unconfirmed" : "refused",
    )
    return false
  }
  return { busy, failed, send }
}
