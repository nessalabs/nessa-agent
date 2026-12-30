import { createContext, type ReactNode } from "react"
import type { ChatFactsReads } from "../adapters/chat-facts-reads"

export const ChatFactsContext = createContext<ChatFactsReads | null>(null)

export function ChatFactsProvider({
  reads,
  children,
}: {
  reads: ChatFactsReads | undefined
  children: ReactNode
}) {
  return (
    <ChatFactsContext.Provider value={reads ?? null}>
      {children}
    </ChatFactsContext.Provider>
  )
}
