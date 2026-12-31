import { createContext, useContext, useMemo, type ReactNode } from "react"
import { useChatLook } from "../../ui/use-chat-look"
import { foundDatabases, type FoundDatabases } from "../application/found-databases"
import type { DatabasesSource } from "../application/ports"

export const DatabasesContext = createContext<FoundDatabases | undefined>(undefined)

export function DatabasesProvider({
  value,
  children,
}: {
  value: DatabasesSource | undefined
  children: ReactNode
}) {
  const databases = useMemo(() => (value ? foundDatabases(value) : undefined), [value])
  return <DatabasesContext value={databases}>{children}</DatabasesContext>
}

export function useHasDatabase(sessionId: string | undefined, isWorking: boolean) {
  const found = useContext(DatabasesContext)
  const chat = useMemo(
    () => (sessionId === undefined ? undefined : found?.chat(sessionId)),
    [found, sessionId],
  )
  return useChatLook(chat, isWorking)
}
