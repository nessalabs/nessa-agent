import { chatLooks, type ChatLook } from "../../application/chat-looks"
import type { Told } from "../model/page"
import { unanswered, type DatabasesSource } from "./ports"

export interface FoundDatabases {
  readonly chat: (sessionId: string) => ChatLook<Told>
  readonly source: DatabasesSource
}

export function foundDatabases(source: DatabasesSource): FoundDatabases {
  const chat = chatLooks(
    (sessionId) =>
      source.ask(sessionId, sessionId, { ask: 0, about: "find" }).catch(() => unanswered),
    (told) => (told.told === "found" ? told.databases.items.length > 0 : undefined),
  )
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
