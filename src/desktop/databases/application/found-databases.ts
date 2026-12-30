import type { DatabasesSource } from "./ports"

export interface FoundInChat {
  readonly snapshot: () => boolean
  readonly subscribe: (listener: () => void) => () => void
  readonly look: () => void
}

export interface FoundDatabases {
  readonly chat: (sessionId: string) => FoundInChat
}

export function foundDatabases(source: DatabasesSource): FoundDatabases {
  const chats = new Map<string, FoundInChat>()

  const newChat = (sessionId: string): FoundInChat => {
    const watching = new Set<() => void>()
    let has = false
    let isLooking = false
    let looksAgain = false
    const look = async () => {
      if (isLooking) {
        looksAgain = true
        return
      }
      isLooking = true
      do {
        looksAgain = false
        const told = await source
          .ask(sessionId, sessionId, { ask: 0, about: "find" })
          .catch(() => undefined)
        const now = told?.told === "found" ? told.databases.items.length > 0 : has
        if (now === has) continue
        has = now
        for (const listener of watching) listener()
      } while (looksAgain && watching.size > 0)
      isLooking = false
    }
    return {
      snapshot: () => has,
      look: () => void look(),
      subscribe: (listener) => {
        watching.add(listener)
        if (watching.size === 1) void look()
        return () => void watching.delete(listener)
      },
    }
  }

  return {
    chat: (sessionId) => {
      const chat = chats.get(sessionId) ?? newChat(sessionId)
      chats.set(sessionId, chat)
      return chat
    },
  }
}
