import { createContext, useContext, type ReactNode } from "react"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { UsageGateway } from "../adapters/usage-gateway"
import type { EnterpriseGateway } from "../enterprise/adapters/enterprise-gateway"
import { EnterpriseProvider } from "../enterprise/ui/enterprise-context"
import { useBelonging, type BelongingRead } from "./use-belonging"
import { noLimits, useLimits, type LimitsRead } from "./use-limits"

export const TeamsContext = createContext<TeamsGateway | undefined>(undefined)
export const UsageContext = createContext<UsageGateway | undefined>(undefined)
export const BelongingContext = createContext<BelongingRead>({
  belonging: "alone",
  reread: () => {},
})
export const LimitsContext = createContext<LimitsRead>(noLimits)

export function TeamsProvider({
  gateway,
  usage,
  enterprise,
  children,
}: {
  gateway: TeamsGateway | undefined
  usage?: UsageGateway | undefined
  enterprise?: EnterpriseGateway | undefined
  children: ReactNode
}) {
  const activeWorkspace = useActiveWorkspace()
  const activeWorkspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const orgActive = activeWorkspace !== undefined && !activeWorkspace.isLocal
  const limits = useLimits(usage, activeWorkspaceId)
  const belonging = useBelonging({
    teams: gateway,
    enterprise,
    workspaceId: activeWorkspaceId,
    onThisDevice: !orgActive,
  })
  return (
    <TeamsContext.Provider value={gateway}>
      <UsageContext.Provider value={usage}>
        <LimitsContext.Provider value={limits}>
          <BelongingContext.Provider value={belonging}>
            <EnterpriseProvider gateway={enterprise}>{children}</EnterpriseProvider>
          </BelongingContext.Provider>
        </LimitsContext.Provider>
      </UsageContext.Provider>
    </TeamsContext.Provider>
  )
}

export function useUsageAccess() {
  return useContext(LimitsContext).access
}
