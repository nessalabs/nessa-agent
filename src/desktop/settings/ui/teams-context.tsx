import { createContext, type ReactNode } from "react"
import type { TeamsGateway } from "../adapters/teams-gateway"

export const TeamsContext = createContext<TeamsGateway | undefined>(undefined)

export function TeamsProvider({
  gateway,
  children,
}: {
  gateway: TeamsGateway | undefined
  children: ReactNode
}) {
  return <TeamsContext.Provider value={gateway}>{children}</TeamsContext.Provider>
}
