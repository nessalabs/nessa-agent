import { useCallback, useMemo } from "react"
import { useTeamRead } from "../../teams"
import type { TeamsGateway } from "../adapters/teams-gateway"
import type { EnterpriseGateway } from "../enterprise/adapters/enterprise-gateway"
import { belongingOf, type Belonging } from "../model/belonging"

export interface BelongingRead {
  readonly belonging: Belonging
  readonly reread: () => void
}

export function useBelonging({
  teams,
  enterprise,
  workspaceId,
  onThisDevice,
}: {
  teams: TeamsGateway | undefined
  enterprise: EnterpriseGateway | undefined
  workspaceId: string
  onThisDevice: boolean
}): BelongingRead {
  const [membership, rereadMembership] = useTeamRead(
    useMemo(() => (teams ? () => teams.membership() : undefined), [teams]),
    teams ? `membership:${workspaceId}` : "",
  )
  const [status, rereadStatus] = useTeamRead(
    useMemo(() => (enterprise ? () => enterprise.status() : undefined), [enterprise]),
    enterprise ? `enterprise:${workspaceId}` : "",
  )
  const belonging = belongingOf({
    onThisDevice,
    membership: membership.kind === "read" ? membership.value : undefined,
    inEnterprise: status.kind === "read" && !status.value.ofOne,
  })
  const reread = useCallback(() => {
    rereadMembership()
    rereadStatus()
  }, [rereadMembership, rereadStatus])
  return useMemo(() => ({ belonging, reread }), [belonging, reread])
}
