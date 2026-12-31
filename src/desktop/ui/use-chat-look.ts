import { useEffect, useRef, useSyncExternalStore } from "react"
import type { ChatLook } from "../application/chat-looks"

export function useWhenTurnEnds(isWorking: boolean, ended: () => unknown) {
  const was = useRef(isWorking)
  useEffect(() => {
    if (was.current && !isWorking) ended()
    was.current = isWorking
  }, [isWorking, ended])
}

const quiet = () => () => {}
const none = () => false
const nothing = () => {}

export function useChatLook(
  chat: ChatLook<unknown> | undefined,
  isWorking: boolean,
): boolean {
  useWhenTurnEnds(isWorking, chat?.look ?? nothing)
  return useSyncExternalStore(chat?.subscribe ?? quiet, chat?.snapshot ?? none)
}
