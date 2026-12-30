import { createContext, useMemo, type ReactNode } from "react"
import { useClock } from "../../../clock"
import { ChatFactsReads, type ChatFactsSource } from "../adapters/chat-facts-reads"

export const ChatFactsContext = createContext<ChatFactsReads | null>(null)

export function ChatFactsProvider({
  source,
  children,
}: {
  source: ChatFactsSource | undefined
  children: ReactNode
}) {
  const now = useClock()
  const reads = useMemo(
    () => (source ? new ChatFactsReads(source, now) : null),
    [source, now],
  )
  return <ChatFactsContext.Provider value={reads}>{children}</ChatFactsContext.Provider>
}
