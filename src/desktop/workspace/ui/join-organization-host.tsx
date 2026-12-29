import { Dialog } from "@nessa-ui/react/dialog"
import { Suspense, useEffect, useState } from "react"
import { hasNativeHost } from "../../../host"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import {
  loadAddOrganization,
  windowHostedReturn,
  type AddOrganizationProps,
  type HostedReturnPort,
} from "../../devices"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import { useActiveWorkspaceController } from "./active-workspace-context"
import "./join-organization-host.css"

const joinCardSurface = lazySurface<AddOrganizationProps>("Join a team", () =>
  loadAddOrganization().then((m) => ({ default: m.AddOrganization })),
)
const defaultOpenInBrowser = (url: string) => openInBrowser(hasNativeHost())(url)

export function openJoinOrganization(address?: string) {
  desktopEventBus.emit("join-organization", { address })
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
  const [address, setAddress] = useState<string>()
  const [placed, setPlaced] = useState(false)

  useEffect(
    () =>
      desktopEventBus.on("join-organization", (asked) => {
        setAddress(asked.address)
        setOpen(true)
      }),
    [],
  )

  if (!controller || !open) return null

  const close = () => {
    setOpen(false)
    setPlaced(false)
  }

  return (
    <SurfaceBoundary place="overlay" onClose={close}>
      <Dialog
        open
        size="md"
        title="Join a team"
        titleHidden
        overlayClassName="join-organization-overlay"
        onOpenAutoFocus={() => setPlaced(true)}
        onOpenChange={(next) => {
          if (!next) close()
        }}
      >
        {placed ? (
          <Suspense fallback={null}>
            <joinCardSurface.Surface
              registry={registry}
              hostedReturn={hostedReturn}
              openInBrowser={openUrl}
              address={address}
              onDone={(gatewayId) => {
                if (gatewayId) controller.joinSucceeded(gatewayId)
                close()
              }}
            />
          </Suspense>
        ) : null}
      </Dialog>
    </SurfaceBoundary>
  )
}
