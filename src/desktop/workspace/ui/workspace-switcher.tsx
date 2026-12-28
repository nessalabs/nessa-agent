import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuSeparator,
} from "../../ui/menu"
import { workspaceConnectionLabel } from "../model/active-workspace"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./active-workspace-context"
import { openJoinOrganization } from "./join-organization-host"
import "./workspace-switcher.css"

export function WorkspaceSwitcher() {
  const activeWorkspace = useActiveWorkspace()
  const controller = useActiveWorkspaceController()

  if (!activeWorkspace || !controller) return null

  const activeStatus = activeWorkspace.activeGateway
    ? workspaceConnectionLabel(activeWorkspace.activeGateway.status)
    : "Connected"

  return (
    <div className="gateway-switcher">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="gateway-switcher-trigger"
            aria-label={`Workspace: ${activeWorkspace.activeLabel}`}
            data-workspace-switcher=""
            data-active-workspace={activeWorkspace.activeWorkspaceId}
          >
            <span className="gateway-switcher-glyph" aria-hidden="true">
              <DesktopIcon name="workspace" size={15} />
              {activeStatus === "Connected" ? null : (
                <span className="gateway-switcher-dot" data-status={activeStatus} />
              )}
            </span>
            <span className="gateway-switcher-label">{activeWorkspace.activeLabel}</span>
            <span className="gateway-switcher-chevron" aria-hidden="true">
              <DesktopIcon name="chevronDown" size={14} />
            </span>
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          sideOffset={4}
          className="gateway-switcher-menu"
          data-workspace-switcher-menu=""
        >
          <MenuLabel>Workspaces</MenuLabel>
          {activeWorkspace.workspaces.map((ws) => {
            const statusLabel = workspaceConnectionLabel(ws.status)
            const active = ws.gatewayId === activeWorkspace.activeWorkspaceId
            return (
              <MenuItem
                key={ws.gatewayId}
                data-workspace-option={ws.gatewayId}
                data-workspace-active={active ? "true" : undefined}
                onSelect={() => controller.switchWorkspace(ws.gatewayId)}
              >
                <span className="gateway-switcher-option">
                  <span
                    className="gateway-switcher-dot"
                    data-status={statusLabel}
                    aria-hidden="true"
                  />
                  <span className="gateway-switcher-option-text">
                    <span className="gateway-switcher-option-name">{ws.label}</span>
                    <span className="gateway-switcher-option-status">{statusLabel}</span>
                  </span>
                  {active ? (
                    <span className="gateway-switcher-check" aria-hidden="true">
                      <DesktopIcon name="check" size={14} />
                    </span>
                  ) : null}
                </span>
              </MenuItem>
            )
          })}
          <MenuSeparator />
          <MenuItem
            data-workspace-action="join-organization"
            onSelect={openJoinOrganization}
          >
            Join an organization…
          </MenuItem>
          {!activeWorkspace.isLocal ? (
            <MenuItem
              data-workspace-action="sign-out-organization"
              onSelect={() =>
                void controller.signOutOrganization(activeWorkspace.activeWorkspaceId)
              }
            >
              Sign out of {activeWorkspace.activeLabel}
            </MenuItem>
          ) : null}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}
