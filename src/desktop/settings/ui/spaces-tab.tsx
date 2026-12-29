import { Button } from "@nessa-ui/react/button"
import {
  WorkspaceMark,
  openJoinOrganization,
  spaceName,
  useActiveWorkspace,
  useActiveWorkspaceController,
  workspaceConnectionLabel,
  type GatewaySnapshot,
} from "../../workspace"
import { DesktopIcon } from "../../ui/icons"
import { SettingsHeaderAction } from "./settings-controls"

function spaceDetail(workspace: GatewaySnapshot): string {
  const connection = workspaceConnectionLabel(workspace.status)
  return workspace.isLocal && connection === "Connected" ? "This device" : connection
}

export function SpacesTab() {
  const active = useActiveWorkspace()
  const controller = useActiveWorkspaceController()
  const workspaces = active?.workspaces ?? []
  return (
    <div className="settings-teams teams-page" data-settings-spaces="">
      <SettingsHeaderAction>
        <Button
          variant="inverse"
          size="30"
          data-join-organization=""
          onClick={openJoinOrganization}
        >
          Join a team…
        </Button>
      </SettingsHeaderAction>
      <div className="teams-card">
        {workspaces.map((workspace) => {
          const here = workspace.gatewayId === active?.activeWorkspaceId
          const about = (
            <>
              <WorkspaceMark workspace={workspace} large />
              <span className="teams-row-text">
                <span className="teams-row-name">{spaceName(workspace)}</span>
                <span className="teams-row-detail">{spaceDetail(workspace)}</span>
              </span>
            </>
          )
          const marks = {
            className: "teams-item settings-space",
            "data-space": workspace.gatewayId,
            "aria-current": here ? ("true" as const) : undefined,
          }
          if (workspaces.length < 2)
            return (
              <div key={workspace.gatewayId} {...marks}>
                {about}
              </div>
            )
          return (
            <button
              key={workspace.gatewayId}
              type="button"
              {...marks}
              onClick={() => controller?.switchWorkspace(workspace.gatewayId)}
            >
              {about}
              {here ? <DesktopIcon name="check" size={14} aria-hidden="true" /> : null}
            </button>
          )
        })}
      </div>
    </div>
  )
}
