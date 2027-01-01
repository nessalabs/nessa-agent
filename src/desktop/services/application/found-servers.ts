import { chatLooks, type ChatLook } from "../../application/chat-looks"
import { afterLook, type FoundNow } from "../model/found-server"
import type { ServicesSource } from "./ports"

export interface FoundHere {
  readonly button: ChatLook<FoundNow>
  readonly now: () => FoundNow | undefined
  readonly watch: (changed: () => void) => () => void
}

const unanswered = () => ({ ok: false, why: "unanswered" }) as const

function foundIn(source: ServicesSource): (sessionId: string) => FoundHere {
  const last = new Map<string, FoundNow>()
  const watching = new Map<string, Set<() => void>>()
  const button = chatLooks(
    async (sessionId) => {
      const answer = await source.find(sessionId).catch(unanswered)
      const now = afterLook(last.get(sessionId), answer)
      last.set(sessionId, now)
      for (const changed of [...(watching.get(sessionId) ?? [])]) changed()
      return now
    },
    ({ items }) => items.length > 0,
  )
  const newChat = (sessionId: string): FoundHere => {
    const watchers = new Set<() => void>()
    watching.set(sessionId, watchers)
    return {
      button: button(sessionId),
      now: () => last.get(sessionId),
      watch: (changed) => {
        const watcher = () => changed()
        watchers.add(watcher)
        return () => void watchers.delete(watcher)
      },
    }
  }
  const chats = new Map<string, FoundHere>()
  return (sessionId) => {
    const one = chats.get(sessionId) ?? newChat(sessionId)
    chats.set(sessionId, one)
    return one
  }
}

const owners = new WeakMap<ServicesSource, (sessionId: string) => FoundHere>()

export function foundServersOf(source: ServicesSource, sessionId: string): FoundHere {
  const owner = owners.get(source) ?? foundIn(source)
  owners.set(source, owner)
  return owner(sessionId)
}
