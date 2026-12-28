import { createContext, useMemo, type ReactNode } from "react"
import type { Shown } from "../../../teams/model/team-reads"
import { useAnsweredTeamRead } from "../../../teams/ui/use-team-read"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"
import type { EnterpriseStatus } from "../model/enterprise-page"

export interface EnterpriseStatusRead {
  readonly shown: Shown<EnterpriseStatus>
  readonly answered: () => Promise<void>
}

export const EnterpriseContext = createContext<EnterpriseGateway | undefined>(undefined)
export const EnterpriseStatusContext = createContext<EnterpriseStatusRead>({
  shown: { kind: "reading" },
  answered: async () => {},
})

const whenAsked = { onMount: false } as const

export function EnterpriseProvider({
  gateway,
  children,
}: {
  gateway: EnterpriseGateway | undefined
  children: ReactNode
}) {
  const workspaceId = useActiveWorkspace()?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const [shown, , answered] = useAnsweredTeamRead(
    useMemo(() => (gateway ? () => gateway.status() : undefined), [gateway]),
    `enterprise:${workspaceId}`,
    whenAsked,
  )
  const read = useMemo(() => ({ shown, answered }), [shown, answered])
  return (
    <EnterpriseContext.Provider value={gateway}>
      <EnterpriseStatusContext.Provider value={read}>
        {children}
      </EnterpriseStatusContext.Provider>
    </EnterpriseContext.Provider>
  )
}
