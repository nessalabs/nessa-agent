import { Dialog } from "@nessa-ui/react/dialog"
import { lazy, Suspense, useEffect, useState } from "react"
import { hasNativeHost } from "../../../host"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import {
  loadAddOrganization,
  windowHostedReturn,
  type HostedReturnPort,
} from "../../devices"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import { useActiveWorkspaceController } from "./active-workspace-context"
import "./join-organization-host.css"

const LazyAddOrganization = lazy(() =>
  loadAddOrganization().then((m) => ({ default: m.AddOrganization })),
)
const defaultOpenInBrowser = (url: string) => openInBrowser(hasNativeHost())(url)

export function openJoinOrganization() {
  desktopEventBus.emit("join-organization")
}

export interface JoinOrganizationHostProps {
  readonly registry?: GatewayRegistryPort
  readonly hostedReturn?: HostedReturnPort
  readonly openInBrowser?: (url: string) => void
}

export function JoinOrganizationHost({
  registry: givenRegistry,
  hostedReturn = windowHostedReturn,
  openInBrowser: openUrl = defaultOpenInBrowser,
}: JoinOrganizationHostProps = {}) {
  const controller = useActiveWorkspaceController()
  const contextRegistry = useGatewayRegistry()
  const registry = givenRegistry ?? contextRegistry
  const [open, setOpen] = useState(false)

  useEffect(() => desktopEventBus.on("join-organization", () => setOpen(true)), [])

  if (!controller || !open) return null

  return (
    <Dialog
      open
      size="md"
      title="Join an organization"
      titleHidden
      overlayClassName="join-organization-overlay"
      onOpenChange={(next) => {
        if (!next) setOpen(false)
      }}
    >
      <Suspense fallback={null}>
        <LazyAddOrganization
          registry={registry}
          hostedReturn={hostedReturn}
          openInBrowser={openUrl}
          surface="dialog"
          onDone={(gatewayId) => {
            if (gatewayId) controller.joinSucceeded(gatewayId)
            setOpen(false)
          }}
        />
      </Suspense>
    </Dialog>
  )
}
