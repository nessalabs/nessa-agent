import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  type ReactNode,
} from "react"
import { useFeature } from "../../app-mode"
import { portsThatAnswer } from "../../services/application/answering-ports"
import { ServicesContext } from "../../services/ui/services-context"
import { useChatLook } from "../../ui/use-chat-look"
import { foundRequests, type FoundRequests } from "../application/found-requests"
import type { RequestsSource } from "../application/ports"

export const RequestsContext = createContext<FoundRequests | undefined>(undefined)

export function RequestsProvider({
  value,
  children,
}: {
  value: RequestsSource | undefined
  children: ReactNode
}) {
  const kept = useContext(ServicesContext)
  const services = useFeature("services") ? kept : undefined
  const requests = useMemo(
    () =>
      value &&
      foundRequests(value, services && ((chat) => portsThatAnswer(services, chat))),
    [value, services],
  )
  return <RequestsContext value={requests}>{children}</RequestsContext>
}

export function useHasRequests(
  sessionId: string | undefined,
  { isWorking, servicesAt }: { isWorking: boolean; servicesAt: string | undefined },
): boolean {
  const found = useContext(RequestsContext)
  const chat = useMemo(
    () => (sessionId === undefined ? undefined : found?.chat(sessionId)),
    [found, sessionId],
  )
  const seenAt = useRef(servicesAt)
  useEffect(() => {
    if (seenAt.current === servicesAt) return
    seenAt.current = servicesAt
    void chat?.look()
  }, [chat, servicesAt])
  return useChatLook(chat, isWorking)
}
