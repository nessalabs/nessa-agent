import { useEffect, useRef } from "react"
import type { Conversation } from "../model"
import { useConversationDispatch } from "../adapters/store/hooks"
import { keepsWorking } from "../application/queries/keeps-working"
import { followConversation, unfollowConversation } from "../adapters/store/slice"

export function useFollowedChats(
  conversations: readonly Conversation[],
  activeId: string,
  gatewayAvailable: boolean,
): void {
  const dispatch = useConversationDispatch()
  const followed = useRef(new Set<string>())
  const wanted = gatewayAvailable
    ? conversations
        .filter(
          (item) => item.serverReady && (item.id === activeId || keepsWorking(item)),
        )
        .sort((a, b) => Number(b.id === activeId) - Number(a.id === activeId))
        .map((item) => item.id)
        .join(" ")
    : ""
  useEffect(() => {
    const now = new Set(wanted.split(" ").filter(Boolean))
    for (const id of followed.current) {
      if (now.has(id)) continue
      followed.current.delete(id)
      void dispatch(unfollowConversation(id))
    }
    for (const id of now) {
      if (followed.current.has(id)) continue
      followed.current.add(id)
      void dispatch(followConversation(id))
    }
  }, [dispatch, wanted])
  useEffect(() => {
    const held = followed.current
    return () => {
      for (const id of held) void dispatch(unfollowConversation(id))
      held.clear()
    }
  }, [dispatch])
}
