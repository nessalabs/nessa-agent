import { createContext, type ReactNode } from "react"
import { useFeature } from "../../app-mode"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { useUsageAccess, type UsageAccessRead } from "./use-usage-access"

export const TeamsContext = createContext<TeamsGateway | undefined>(undefined)
export const UsageContext = createContext<UsageGateway | undefined>(undefined)
export const UsageAccessContext = createContext<UsageAccessRead>({
  access: "open",
  ask: () => {},
})

export function TeamsProvider({
  gateway,
  usage,
  children,
}: {
  gateway: TeamsGateway | undefined
  usage?: UsageGateway | undefined
  children: ReactNode
}) {
  const access = useUsageAccess(usage, useFeature("teams"))
  return (
    <TeamsContext.Provider value={gateway}>
      <UsageContext.Provider value={usage}>
        <UsageAccessContext.Provider value={access}>
          {children}
        </UsageAccessContext.Provider>
      </UsageContext.Provider>
    </TeamsContext.Provider>
  )
}
