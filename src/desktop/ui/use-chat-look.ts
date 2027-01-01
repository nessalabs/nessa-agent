import { useEffect, useRef, useSyncExternalStore } from "react"
import type { ChatLook } from "../application/chat-looks"

export type Turn = "working" | number | undefined

export const turnOf = (
  chat: { readonly status: string; readonly updatedAt: number } | undefined,
): Turn => (chat?.status === "running" ? "working" : chat?.updatedAt)

export function useWhenTurnEnds(turn: Turn, ended: () => unknown) {
  const was = useRef(turn)
  useEffect(() => {
    const before = was.current
    was.current = turn
    if (before !== undefined && before !== turn && turn !== "working") ended()
  }, [turn, ended])
}

const quiet = () => () => {}
const none = () => false
const nothing = () => {}

export function useChatLook(chat: ChatLook<unknown> | undefined, turn: Turn): boolean {
  useWhenTurnEnds(turn, chat?.look ?? nothing)
  return useSyncExternalStore(chat?.subscribe ?? quiet, chat?.snapshot ?? none)
}
