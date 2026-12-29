import type { ReactNode } from "react"
import { TeamMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { spaceName, workspaceConnectionLabel } from "../model/active-workspace"
import type { GatewaySnapshot } from "../model/gateway-id"
import "./workspace-menu.css"

export function WorkspaceMark({
  workspace,
  large,
}: {
  workspace: GatewaySnapshot
  large?: boolean
}) {
  const status = workspaceConnectionLabel(workspace.status)
  return (
    <span
      className="gateway-switcher-mark"
      data-size={large ? "large" : undefined}
      aria-hidden="true"
    >
      {workspace.isLocal ? (
        <DesktopIcon name="device" size={16} />
      ) : (
        <TeamMark name={spaceName(workspace)} {...(large ? {} : { small: true })} />
      )}
      {status === "Connected" ? null : (
        <span className="gateway-switcher-dot" data-status={status} />
      )}
    </span>
  )
}

export function WorkspaceMenu({
  active,
  name,
  label,
  workspaces,
  onPick,
  onCloseAutoFocus,
  children,
  ...marks
}: {
  active: GatewaySnapshot | undefined
  name: string
  label: string
  workspaces: readonly GatewaySnapshot[]
  onPick: (gatewayId: string) => void
  onCloseAutoFocus?: () => void
  children?: ReactNode
} & { readonly [mark: `data-${string}`]: string }) {
  const connection = active && workspaceConnectionLabel(active.status)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="gateway-switcher-trigger"
          aria-label={
            connection === undefined || connection === "Connected"
              ? label
              : `${label}, ${connection}`
          }
          {...marks}
        >
          {active ? <WorkspaceMark workspace={active} /> : null}
          <span className="gateway-switcher-label">{name}</span>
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
        {...(onCloseAutoFocus ? { onCloseAutoFocus } : {})}
      >
        {workspaces.map((workspace) => {
          const here = workspace.gatewayId === active?.gatewayId
          return (
            <MenuItem
              key={workspace.gatewayId}
              data-workspace-option={workspace.gatewayId}
              aria-current={here ? "true" : undefined}
              data-workspace-active={here ? "true" : undefined}
              onSelect={() => onPick(workspace.gatewayId)}
            >
              <span className="gateway-switcher-option">
                <WorkspaceMark workspace={workspace} />
                <span className="gateway-switcher-option-text">
                  <span className="gateway-switcher-option-name">
                    {spaceName(workspace)}
                  </span>
                  <span className="gateway-switcher-option-status">
                    {workspaceConnectionLabel(workspace.status)}
                  </span>
                </span>
                {here ? (
                  <span className="gateway-switcher-check" aria-hidden="true">
                    <DesktopIcon name="check" size={14} />
                  </span>
                ) : null}
              </span>
            </MenuItem>
          )
        })}
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
