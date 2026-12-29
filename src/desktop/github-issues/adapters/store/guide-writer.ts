import type { DesktopStore } from "../../../store"
import {
  openSession,
  startChatOutOfSight,
} from "../../../workspace/adapters/store/commands"
import {
  isDefaultChannel,
  sessionOf,
  type WorkspaceState,
} from "../../../workspace/application/workspace-state"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../../workspace/model/gateway-id"
import { guideRequest, type GuideWork } from "../../model/pull-guide"

export interface GuideWriter {
  subscribe(listener: () => void): () => void
  work(repository: string, number: number): GuideWork
  write(repository: string, number: number): boolean
  openChat(repository: string, number: number): void
}

const pullKey = (repository: string, number: number) =>
  `${repository.toLowerCase()}#${number}`

function homeHere({ channels }: WorkspaceState): string | undefined {
  const here = channels.filter(
    ({ id }) => parseQualifiedId(id).gatewayId === LOCAL_GATEWAY_ID,
  )
  return (here.find((channel) => isDefaultChannel(channel.id)) ?? here[0])?.id
}

export function guideWriter(store: DesktopStore): GuideWriter {
  const chats = new Map<string, string>()
  const workOf = (key: string): GuideWork => {
    const sessionId = chats.get(key)
    if (sessionId === undefined) return "none"
    const status = sessionOf(store.getState().workspace, sessionId)?.status
    if (status === "running") return "writing"
    return status === "needs-you" ? "asking" : "ended"
  }
  return {
    subscribe: (listener) => store.subscribe(listener),
    work: (repository, number) => workOf(pullKey(repository, number)),
    write(repository, number) {
      const key = pullKey(repository, number)
      if (workOf(key) === "writing" || workOf(key) === "asking") return true
      const channelId = homeHere(store.getState().workspace)
      if (channelId === undefined) return false
      const sessionId = store.dispatch(
        startChatOutOfSight({ channelId, text: guideRequest(repository, number) }),
      )
      if (sessionId === null) return false
      chats.set(key, sessionId)
      return true
    },
    openChat(repository, number) {
      const sessionId = chats.get(pullKey(repository, number))
      if (sessionId !== undefined) store.dispatch(openSession({ sessionId }))
    },
  }
}
