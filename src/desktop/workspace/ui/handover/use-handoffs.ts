import { useMemo } from "react"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandoverDesk } from "../../adapters/store/selectors"
import { handoffsIn, type Handover } from "../../model/handover"

export function useHandoffs(channel: string | null | undefined) {
  const { asks, chats } = useWorkspaceSelector(selectHandoverDesk)
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  return useMemo(() => {
    const isThere = ({ sessionId, stage }: Handover) =>
      channel === undefined ||
      (Object.hasOwn(sessions, sessionId)
        ? sessions[sessionId]?.channelId === channel
        : stage === "arriving")
    const lists = handoffsIn(asks, chats, isThere)
    const count = lists.asks.length + lists.arriving.length + lists.given.length
    return {
      ...lists,
      isShown: channel !== null && count > 0,
      waiting: lists.asks.length,
    }
  }, [asks, chats, sessions, channel])
}
