import { Dialog } from "@nessa-ui/react/dialog"
import { lazy, Suspense, useEffect, useId, useState } from "react"
import { hasNativeHost } from "../../../host"
import {
  loadAddOrganization,
  loadHostedReturn,
  type HostedReturnPort,
} from "../../devices"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuSeparator,
} from "../../ui/menu"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import { workspaceConnectionLabel } from "../model/active-workspace"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./active-workspace-context"
import "./workspace-switcher.css"

const LazyAddOrganization = lazy(() =>
  loadAddOrganization().then((m) => ({ default: m.AddOrganization })),
)
const defaultHostedReturn: HostedReturnPort = async () => {
  const { browserHostedReturn, nativeHostedReturn } = await loadHostedReturn()
  return (
    hasNativeHost() ? nativeHostedReturn() : browserHostedReturn(window.location.origin)
  )()
}
const defaultOpenInBrowser = (url: string) => openInBrowser(hasNativeHost())(url)

export const JOIN_ORGANIZATION_EVENT = "nessa:join-organization"

export interface WorkspaceSwitcherProps {
  readonly registry?: GatewayRegistryPort
  readonly hostedReturn?: HostedReturnPort
  readonly openInBrowser?: (url: string) => void
}

export function WorkspaceSwitcher({
  registry: givenRegistry,
  hostedReturn = defaultHostedReturn,
  openInBrowser: openUrl = defaultOpenInBrowser,
}: WorkspaceSwitcherProps = {}) {
  const activeWorkspace = useActiveWorkspace()
  const controller = useActiveWorkspaceController()
  const contextRegistry = useGatewayRegistry()
  const registry = givenRegistry ?? contextRegistry
  const [joinOpen, setJoinOpen] = useState(false)

  const joinTitleId = useId()
  useEffect(() => {
    const onJoin = () => setJoinOpen(true)
    window.addEventListener(JOIN_ORGANIZATION_EVENT, onJoin)
    return () => window.removeEventListener(JOIN_ORGANIZATION_EVENT, onJoin)
  }, [])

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
            onSelect={() => setJoinOpen(true)}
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

      {joinOpen ? (
        <Dialog
          open
          size="md"
          title="Join an organization"
          titleHidden
          aria-labelledby={joinTitleId}
          className="workspace-join-dialog"
          onOpenChange={(open) => {
            if (!open) setJoinOpen(false)
          }}
        >
          <Suspense fallback={null}>
            <LazyAddOrganization
              registry={registry}
              hostedReturn={hostedReturn}
              openInBrowser={openUrl}
              surface="dialog"
              titleId={joinTitleId}
              onDone={(gatewayId) => {
                if (gatewayId) controller.joinSucceeded(gatewayId)
                setJoinOpen(false)
              }}
            />
          </Suspense>
        </Dialog>
      ) : null}
    </div>
  )
}
