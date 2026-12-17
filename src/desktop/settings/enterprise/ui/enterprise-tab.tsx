import { useCallback, useContext, useMemo } from "react"
import { useVisibilityPoll } from "../../../../clock"
import { useAnsweredTeamRead } from "../../../teams"
import { DesktopIcon } from "../../../ui/icons"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import { enterpriseFailure, type EnterpriseGateway } from "../adapters/enterprise-gateway"
import { enterprisePage, statusEvery } from "../model/enterprise-page"
import { EnterpriseContext } from "./enterprise-context"
import { EnterprisePage } from "./enterprise-page"

const pollerReads = { onMount: false } as const

export function EnterpriseTab() {
  const gateway = useContext(EnterpriseContext)
  const activeWorkspace = useActiveWorkspace()
  const workspaceId = activeWorkspace?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="teams" />
        <p>Connect a gateway to view its enterprise.</p>
      </div>
    )
  return <Enterprise key={workspaceId} gateway={gateway} workspaceId={workspaceId} />
}

function Enterprise({
  gateway,
  workspaceId,
}: {
  gateway: EnterpriseGateway
  workspaceId: string
}) {
  const [shown, , answered] = useAnsweredTeamRead(
    useCallback(() => gateway.status(), [gateway]),
    `enterprise:${workspaceId}`,
    pollerReads,
  )
  useVisibilityPoll({
    enabled: true,
    intervalMs: statusEvery,
    onPoll: answered,
    mode: "after-settle",
    immediate: true,
  })
  const page = useMemo(() => enterprisePage(shown, enterpriseFailure), [shown])
  return (
    <div className="settings-enterprise" data-settings-enterprise="">
      <EnterprisePage page={page} />
    </div>
  )
}
