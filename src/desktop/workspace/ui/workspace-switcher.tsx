import { useLayoutEffect, useRef } from "react"
import { TeamMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import type {
  ActiveWorkspacePort,
  ActiveWorkspaceSnapshot,
} from "../application/active-workspace"
import { spaceName, workspaceConnectionLabel } from "../model/active-workspace"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./active-workspace-context"
import type { GatewaySnapshot } from "../model/gateway-id"
import { openJoinOrganization } from "./join-organization-host"
import "./workspace-switcher.css"

function WorkspaceMark({ workspace }: { workspace: GatewaySnapshot }) {
  const status = workspaceConnectionLabel(workspace.status)
  return (
    <span className="gateway-switcher-mark" aria-hidden="true">
      {workspace.isLocal ? (
        <DesktopIcon name="device" size={16} />
      ) : (
        <TeamMark name={spaceName(workspace)} small />
      )}
      {status === "Connected" ? null : (
        <span className="gateway-switcher-dot" data-status={status} />
      )}
    </span>
  )
}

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
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="gateway-switcher-trigger"
            aria-label={`Working in ${activeWorkspace.activeLabel}`}
            data-workspace-switcher=""
            data-active-workspace={activeWorkspace.activeWorkspaceId}
          >
            {activeWorkspace.activeGateway ? (
              <WorkspaceMark workspace={activeWorkspace.activeGateway} />
            ) : null}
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
          onCloseAutoFocus={() => {
            if (!root.current) focusBeside(sidebar.current)
          }}
        >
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
                  <WorkspaceMark workspace={ws} />
                  <span className="gateway-switcher-option-text">
                    <span className="gateway-switcher-option-name">{spaceName(ws)}</span>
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
            Join a team…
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
