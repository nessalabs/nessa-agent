import { createContext, useContext, useSyncExternalStore } from "react"
import { createSendings, type Sendings } from "../application/sendings"
import type { AgentView } from "../model/agent-view"
import { cardOf } from "../model/sending"

const SendingsContext = createContext<Sendings>(
  createSendings(async () => ({ kind: "notSent", why: "elsewhere" })),
)

export const SendingsProvider = SendingsContext.Provider

export function useSending({ viewId, version }: AgentView) {
  const sendings = useContext(SendingsContext)
  const card = cardOf({ viewId, version })
  return {
    now: useSyncExternalStore(sendings.subscribe, () => sendings.of(card)),
    send: (sessionId: string, text: string) =>
      sendings.send({ sessionId, viewId, version, text }),
  }
}
