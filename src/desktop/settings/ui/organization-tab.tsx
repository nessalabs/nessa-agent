import { useCallback, useContext, useMemo } from "react"
import {
  OwnsSection,
  ReadFailure,
  listRefusalText,
  teamTree,
  useTeamRead,
} from "../../teams"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../workspace"
import { DesktopIcon } from "../../ui/icons"
import type { TeamsGateway } from "../adapters/teams-gateway"
import { TeamsContext } from "./teams-context"
import { JoinEnterprise } from "../enterprise/ui/admin-sections"
import { EnterpriseStatusContext } from "../enterprise/ui/enterprise-context"
import { mayJoinEnterprise } from "../enterprise/model/enterprise-page"
import { SettingsHeaderAction } from "./settings-controls"
import { useOwnedWork } from "./use-owned-work"
import { useTeamAccounts } from "./use-team-accounts"

export function OrganizationTab() {
  const gateway = useContext(TeamsContext)
  const activeWorkspaceId = useActiveWorkspace()?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  if (!gateway)
    return (
      <div className="settings-empty">
        <DesktopIcon name="workspace" />
        <p>Connect a gateway to view the organization.</p>
      </div>
    )
  return (
    <Organization
      key={activeWorkspaceId}
      gateway={gateway}
      activeWorkspaceId={activeWorkspaceId}
    />
  )
}

function Organization({
  gateway,
  activeWorkspaceId,
}: {
  gateway: TeamsGateway
  activeWorkspaceId: string
}) {
  const [list] = useTeamRead(
    useCallback(() => gateway.list(), [gateway]),
    "teams",
  )
  const listed = list.kind === "read" ? list.value.teams : undefined
  const root = useMemo(() => (listed ? teamTree(listed)?.root : undefined), [listed])
  const { modelKeys, profiles } = useTeamAccounts(
    gateway,
    activeWorkspaceId,
    root?.groupId,
  )
  const owned = useOwnedWork(activeWorkspaceId)
  const enterprise = useContext(EnterpriseStatusContext)
  if (list.kind === "failed")
    return <ReadFailure text={listRefusalText(list.error)} retry={list.retry} />
  if (!root) return <p className="settings-empty-line" role="status" />
  return (
    <div className="settings-teams teams-page" data-settings-organization="">
      {mayJoinEnterprise(enterprise.shown) ? (
        <SettingsHeaderAction>
          <JoinEnterprise onJoined={() => void enterprise.answered()} />
        </SettingsHeaderAction>
      ) : null}
      {modelKeys}
      {profiles}
      <OwnsSection owned={owned.get(root.groupId) ?? []} />
    </div>
  )
}
