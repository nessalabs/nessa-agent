import { useCallback, useContext, useEffect, useMemo, useState } from "react"
import { useVisibilityPoll } from "../../../../clock"
import { useAnsweredTeamRead, type Shown } from "../../../teams"
import { DesktopIcon } from "../../../ui/icons"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import { enterpriseFailure, type EnterpriseGateway } from "../adapters/enterprise-gateway"
import { enterprisePage, opensPage, statusEvery } from "../model/enterprise-page"
import { EnterpriseContext } from "./enterprise-context"
import { EnterpriseOrgPage } from "./enterprise-org-page"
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
  const readNow = useVisibilityPoll({
    enabled: true,
    intervalMs: statusEvery,
    onPoll: answered,
    mode: "after-settle",
    immediate: true,
  })
  const page = useMemo(
    () => enterprisePage(retriedBy(shown, readNow), enterpriseFailure),
    [shown, readNow],
  )
  const [opened, setOpened] = useState<string | undefined>(undefined)
  const org =
    page.kind === "enterprise" && opened !== undefined
      ? page.organizations.find(
          (entry) => entry.organizationId === opened && opensPage(entry),
        )
      : undefined
  useEffect(() => {
    if (opened !== undefined && !org) setOpened(undefined)
  }, [opened, org])
  const left = useCallback(() => {
    setOpened(undefined)
    void answered()
  }, [answered])
  return (
    <div className="settings-enterprise" data-settings-enterprise="">
      {page.kind === "enterprise" && org ? (
        <EnterpriseOrgPage
          gateway={gateway}
          workspaceId={workspaceId}
          enterpriseName={page.name}
          org={org}
          onBack={() => setOpened(undefined)}
          onLeft={left}
          onStatus={() => void answered()}
        />
      ) : (
        <EnterprisePage page={page} onOpen={setOpened} reread={readNow} />
      )}
    </div>
  )
}

function retriedBy<T>(shown: Shown<T>, retry: () => void): Shown<T> {
  if (shown.kind === "failed") return { ...shown, retry }
  if (shown.kind === "read" && shown.stale)
    return { ...shown, stale: { ...shown.stale, retry } }
  return shown
}
