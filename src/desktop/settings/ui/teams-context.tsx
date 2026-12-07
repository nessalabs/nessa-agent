import { createContext, useContext, type ReactNode } from "react"
import { useFeature } from "../../app-mode"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import { noLimits, useLimits, type LimitsRead } from "./use-limits"

export const TeamsContext = createContext<TeamsGateway | undefined>(undefined)
export const UsageContext = createContext<UsageGateway | undefined>(undefined)
export const LimitsContext = createContext<LimitsRead>(noLimits)

export function TeamsProvider({
  gateway,
  usage,
  children,
}: {
  gateway: TeamsGateway | undefined
  usage?: UsageGateway | undefined
  children: ReactNode
}) {
  const limits = useLimits(usage, useFeature("teams"))
  return (
    <TeamsContext.Provider value={gateway}>
      <UsageContext.Provider value={usage}>
        <LimitsContext.Provider value={limits}>{children}</LimitsContext.Provider>
      </UsageContext.Provider>
    </TeamsContext.Provider>
  )
}

export function useUsageAccess() {
  return useContext(LimitsContext).access
}
