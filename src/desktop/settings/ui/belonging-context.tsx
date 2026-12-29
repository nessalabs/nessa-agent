import { createContext, useCallback, useContext, useMemo, type ReactNode } from "react"
import { useTeamRead } from "../../teams/ui/use-team-read"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { enterpriseFailure } from "../enterprise/adapters/enterprise-gateway"
import { isEnterprise } from "../enterprise/model/enterprise-page"
import { EnterpriseStatusContext } from "../enterprise/ui/enterprise-context"
import { belongingOf, type Belonging } from "../model/belonging"

export interface BelongingRead {
  readonly belonging: Belonging
  readonly reread: () => void
}

export const BelongingContext = createContext<BelongingRead>({
  belonging: "organization",
  reread: () => {},
})

export function useOffersTeams(): boolean {
  const { belonging } = useContext(BelongingContext)
  return belonging !== "alone"
}

export function useInAnyTeam(): boolean {
  const offersTeams = useOffersTeams()
  const workspaces = useActiveWorkspace()?.workspaces
  return offersTeams || (workspaces?.some((each) => !each.isLocal) ?? false)
}

export function BelongingProvider({
  teams,
  children,
}: {
  teams: TeamsGateway | undefined
  children: ReactNode
}) {
  const activeWorkspace = useActiveWorkspace()
  const workspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const [membership, rereadMembership] = useTeamRead(
    useMemo(() => (teams ? () => teams.membership() : undefined), [teams]),
    teams ? `membership:${workspaceId}` : "",
  )
  const { shown: status, answered: askStatus } = useContext(EnterpriseStatusContext)
  const belonging = belongingOf({
    onThisDevice: activeWorkspace?.isLocal ?? true,
    membership: membership.kind === "read" ? membership.value : undefined,
    inEnterprise: isEnterprise(status, enterpriseFailure),
  })
  const reread = useCallback(() => {
    rereadMembership()
    void askStatus()
  }, [rereadMembership, askStatus])
  const read = useMemo(() => ({ belonging, reread }), [belonging, reread])
  return <BelongingContext.Provider value={read}>{children}</BelongingContext.Provider>
}
