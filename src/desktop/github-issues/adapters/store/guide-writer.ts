import type { DesktopStore } from "../../../store"
import {
  openSession,
  startChatOutOfSight,
} from "../../../workspace/adapters/store/commands"
import { sessionOf } from "../../../workspace/application/workspace-state"
import { DEFAULT_CHANNEL_ID } from "../../../workspace/model/gateway-id"
import { itemKey } from "../../model/github-issues-model"
import { guideRequest, type GuideWork } from "../../model/pull-guide"

export interface GuideWriter {
  subscribe(listener: () => void): () => void
  work(repository: string, number: number): GuideWork
  write(repository: string, number: number): boolean
  openChat(repository: string, number: number): void
}

export function guideWriter(store: DesktopStore): GuideWriter {
  const chats = new Map<string, string>()
  const listeners = new Set<() => void>()
  const workOf = (key: string): GuideWork => {
    const sessionId = chats.get(key)
    if (sessionId === undefined) return "none"
    const status = sessionOf(store.getState().workspace, sessionId)?.status
    if (status === undefined) return "none"
    if (status === "running") return "writing"
    return status === "needs-you" ? "asking" : "ended"
  }
  return {
    subscribe(listener) {
      const leave = store.subscribe(listener)
      listeners.add(listener)
      return () => {
        leave()
        listeners.delete(listener)
      }
    },
    work: (repository, number) => workOf(itemKey(repository, number)),
    write(repository, number) {
      const key = itemKey(repository, number)
      if (workOf(key) === "writing" || workOf(key) === "asking") return true
      const sessionId = store.dispatch(
        startChatOutOfSight({
          channelId: DEFAULT_CHANNEL_ID,
          text: guideRequest(repository, number),
        }),
      )
      if (sessionId === null) return false
      chats.set(key, sessionId)
      for (const listener of listeners) listener()
      return true
    },
    openChat(repository, number) {
      const sessionId = chats.get(itemKey(repository, number))
      if (sessionId !== undefined) store.dispatch(openSession({ sessionId }))
    },
  }
}
