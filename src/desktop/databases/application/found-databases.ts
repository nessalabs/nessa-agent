import type { Told } from "../model/page"
import { unanswered, type DatabasesSource } from "./ports"

export interface FoundInChat {
  readonly snapshot: () => boolean
  readonly subscribe: (listener: () => void) => () => void
  readonly look: () => Promise<Told>
}

export interface FoundDatabases {
  readonly chat: (sessionId: string) => FoundInChat
  readonly source: DatabasesSource
}

export function foundDatabases(source: DatabasesSource): FoundDatabases {
  const chats = new Map<string, FoundInChat>()

  const newChat = (sessionId: string): FoundInChat => {
    const watching = new Set<() => void>()
    let has = false
    let going: Promise<Told> | undefined
    let next: Promise<Told> | undefined
    const find = async () => {
      const told = await source
        .ask(sessionId, sessionId, { ask: 0, about: "find" })
        .catch(() => unanswered)
      going = undefined
      const now = told.told === "found" ? told.databases.items.length > 0 : has
      if (now !== has) {
        has = now
        for (const listener of watching) listener()
      }
      return told
    }
    const look = (): Promise<Told> => {
      if (going === undefined) return (going = find())
      next ??= going.then(() => {
        next = undefined
        return look()
      })
      return next
    }
    return {
      snapshot: () => has,
      look,
      subscribe: (listener) => {
        watching.add(listener)
        if (watching.size === 1) void look()
        return () => void watching.delete(listener)
      },
    }
  }

  const chat = (sessionId: string) => {
    const one = chats.get(sessionId) ?? newChat(sessionId)
    chats.set(sessionId, one)
    return one
  }

  return {
    chat,
    source: {
      ask: (sessionId, view, question) =>
        question.about === "find"
          ? chat(sessionId).look()
          : source.ask(sessionId, view, question),
    },
  }
}
