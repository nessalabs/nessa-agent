import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useSyncExternalStore,
  type ReactNode,
} from "react"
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

export function useWhenTurnEnds(isWorking: boolean, ended: () => unknown) {
  const was = useRef(isWorking)
  useEffect(() => {
    if (was.current && !isWorking) ended()
    was.current = isWorking
  }, [isWorking, ended])
}

const quiet = () => () => {}
const none = () => false
const nothing = () => {}

export function useHasDatabase(sessionId: string | undefined, isWorking: boolean) {
  const found = useContext(DatabasesContext)
  const chat = useMemo(
    () => (sessionId === undefined ? undefined : found?.chat(sessionId)),
    [found, sessionId],
  )
  useWhenTurnEnds(isWorking, chat?.look ?? nothing)
  return useSyncExternalStore(chat?.subscribe ?? quiet, chat?.snapshot ?? none)
}
