import { useContext, useSyncExternalStore } from "react"
import { useVisibilityPoll } from "../../../clock"
import { useChatLook, type Turn } from "../../ui/use-chat-look"
import { foundServersOf } from "../application/found-servers"
import type { ServicesSource } from "../application/ports"
import { ServicesContext } from "./services-context"

const LOOK_AGAIN_MS = 5_000

export function useHasFoundServers(sessionId: string | undefined, turn: Turn): boolean {
  const source = useContext(ServicesContext)
  const here =
    source && sessionId !== undefined ? foundServersOf(source, sessionId) : undefined
  return useChatLook(here?.button, turn)
}

export function useFoundServers(
  source: ServicesSource,
  sessionId: string,
  looks: boolean,
) {
  const { button, now, watch } = foundServersOf(source, sessionId)
  const look = async () => {
    await button.look()
  }
  useVisibilityPoll({
    enabled: looks,
    intervalMs: LOOK_AGAIN_MS,
    mode: "after-settle",
    immediate: true,
    onPoll: look,
  })
  const found = useSyncExternalStore(watch, now)
  return { found: looks ? found : undefined, look }
}
