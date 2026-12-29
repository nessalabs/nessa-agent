import { useLayoutEffect, useRef } from "react"
import { MenuItem, MenuSeparator } from "../../ui/menu"
import type {
  ActiveWorkspacePort,
  ActiveWorkspaceSnapshot,
} from "../application/active-workspace"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./active-workspace-context"
import { canReconnect } from "../model/gateway-id"
import { openJoinOrganization } from "./join-organization-host"
import { WorkspaceMenu } from "./workspace-menu"
import "./workspace-switcher.css"

function focusBeside(sidebar: HTMLElement | null) {
  const next = [
    ...(sidebar?.querySelectorAll<HTMLElement>("button, a[href]") ?? []),
  ].find((each) => !each.closest(".gateway-switcher, [hidden]"))
  next?.focus()
}

export function WorkspaceSwitcher() {
  const activeWorkspace = useActiveWorkspace()
  const controller = useActiveWorkspaceController()
  if (!activeWorkspace || !controller || activeWorkspace.workspaces.length < 2)
    return null
  return <SwitcherMenu activeWorkspace={activeWorkspace} controller={controller} />
}

function SwitcherMenu({
  activeWorkspace,
  controller,
}: {
  activeWorkspace: ActiveWorkspaceSnapshot
  controller: ActiveWorkspacePort
}) {
  const root = useRef<HTMLDivElement>(null)
  const sidebar = useRef<HTMLElement>(null)

  useLayoutEffect(() => {
    const switcher = root.current
    const beside = switcher?.parentElement ?? null
    sidebar.current = beside
    return () => {
      if (switcher?.contains(document.activeElement)) focusBeside(beside)
    }
  }, [])

  return (
    <div ref={root} className="gateway-switcher">
      <WorkspaceMenu
        active={activeWorkspace.activeGateway}
        name={activeWorkspace.activeLabel}
        label={`Working in ${activeWorkspace.activeLabel}`}
        workspaces={activeWorkspace.workspaces}
        onPick={(gatewayId) => controller.switchWorkspace(gatewayId)}
        onCloseAutoFocus={() => {
          if (!root.current) focusBeside(sidebar.current)
        }}
        data-workspace-switcher=""
        data-active-workspace={activeWorkspace.activeWorkspaceId}
      >
        <MenuSeparator />
        <MenuItem
          data-workspace-action="join-organization"
          onSelect={() => openJoinOrganization()}
        >
          Join a team…
        </MenuItem>
        {activeWorkspace.activeGateway && canReconnect(activeWorkspace.activeGateway) ? (
          <MenuItem
            data-workspace-action="reconnect-organization"
            onSelect={() =>
              controller.reconnectOrganization(activeWorkspace.activeWorkspaceId)
            }
          >
            Reconnect to {activeWorkspace.activeLabel}
          </MenuItem>
        ) : null}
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
      </WorkspaceMenu>
    </div>
  )
}
