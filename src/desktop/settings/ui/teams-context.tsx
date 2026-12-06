import { createContext, type ReactNode } from "react"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"

export const TeamsContext = createContext<TeamsGateway | undefined>(undefined)
export const UsageContext = createContext<UsageGateway | undefined>(undefined)

export function TeamsProvider({
  gateway,
  usage,
  children,
}: {
  gateway: TeamsGateway | undefined
  usage?: UsageGateway | undefined
  children: ReactNode
}) {
  return (
    <TeamsContext.Provider value={gateway}>
      <UsageContext.Provider value={usage}>{children}</UsageContext.Provider>
    </TeamsContext.Provider>
  )
}
