/**
 * Sidebar workspace switcher and Join Organization dialog host (issue #2242, WORKSP-003).
 *
 * Mounted at the top of `SidebarFrame` so the active workspace stays visible
 * across `ThreeColumns`, `SessionsInSidebar`, and `IssuesSidebar`. Also listens
 * for `nessa:join-organization` window events dispatched by Settings › People/Teams
 * so there is a single Join Organization dialog in the window.
 */
import { Dialog } from "@nessa-ui/react/dialog"
import { lazy, Suspense, useEffect, useState } from "react"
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

/** Window event dispatched by Settings › People/Teams to open the Join Organization dialog. */
export const JOIN_ORGANIZATION_EVENT = "nessa:join-organization"

export interface WorkspaceSwitcherProps {
  /** Overrides for tests; defaults to the window's gateway registry and host return seam. */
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
    <div className="workspace-switcher">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="workspace-switcher-trigger"
            aria-label={`Workspace: ${activeWorkspace.activeLabel}`}
            data-workspace-switcher=""
            data-active-workspace={activeWorkspace.activeWorkspaceId}
          >
            <span className="workspace-switcher-glyph" aria-hidden="true">
              <span className="workspace-switcher-dot" data-status={activeStatus} />
            </span>
            <span className="workspace-switcher-label">
              {activeWorkspace.activeLabel}
            </span>
            <span className="workspace-switcher-chevron" aria-hidden="true">
              <DesktopIcon name="chevronDown" size={14} />
            </span>
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          sideOffset={4}
          className="workspace-switcher-menu"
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
                <span className="workspace-switcher-option">
                  <span
                    className="workspace-switcher-dot"
                    data-status={statusLabel}
                    aria-hidden="true"
                  />
                  <span className="workspace-switcher-option-text">
                    <span className="workspace-switcher-option-name">{ws.label}</span>
                    <span className="workspace-switcher-option-status">
                      {statusLabel}
                    </span>
                  </span>
                  {active ? (
                    <span className="workspace-switcher-check" aria-hidden="true">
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
          size="sm"
          title="Join an organization"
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
              embedded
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
