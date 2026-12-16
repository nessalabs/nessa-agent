/**
 * First-launch workspace picker (issue #2242, WORKSP-002).
 *
 * Mounted as an opaque full-window cover (`data-cover="workspace-first-launch"`)
 * while `activeWorkspace.chosen === false`. Asks one question with two clear
 * paths — Join my organization or Work on this Mac — and hands the choice to
 * `ActiveWorkspaceController`.
 */
import { Button } from "@nessa-ui/react/button"
import { lazy, Suspense, useState } from "react"
import { hasNativeHost } from "../../../host"
import {
  loadAddOrganization,
  loadHostedReturn,
  type HostedReturnPort,
} from "../../devices"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { useGatewayRegistry } from "../../settings/ui/settings-wiring"
import { DesktopIcon } from "../../ui/icons"
import type { GatewayRegistryPort } from "../application/gateway-registry"
import {
  useActiveWorkspace,
  useActiveWorkspaceController,
} from "./active-workspace-context"
import "./workspace-first-launch.css"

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

export interface WorkspaceFirstLaunchProps {
  /** Overrides for tests; defaults to the window's gateway registry and host return seam. */
  readonly registry?: GatewayRegistryPort
  readonly hostedReturn?: HostedReturnPort
  readonly openInBrowser?: (url: string) => void
}

export function WorkspaceFirstLaunch({
  registry: givenRegistry,
  hostedReturn = defaultHostedReturn,
  openInBrowser: openUrl = defaultOpenInBrowser,
}: WorkspaceFirstLaunchProps = {}) {
  const activeWorkspace = useActiveWorkspace()
  const controller = useActiveWorkspaceController()
  const contextRegistry = useGatewayRegistry()
  const registry = givenRegistry ?? contextRegistry
  const [step, setStep] = useState<"choose" | "join">("choose")

  if (!activeWorkspace || activeWorkspace.chosen) return null

  return (
    <main
      className="workspace-first-launch"
      data-cover="workspace-first-launch"
      data-workspace-first-launch={step}
      data-tauri-drag-region
      aria-label="Choose your workspace"
    >
      <div className="workspace-first-launch-body">
        {step === "choose" ? (
          <>
            <header className="workspace-first-launch-head">
              <h1 className="workspace-first-launch-title">
                How would you like to work?
              </h1>
              <p className="workspace-first-launch-subtitle">
                Choose a workspace to start in. You can switch between workspaces or join
                an organization anytime.
              </p>
            </header>
            <div className="workspace-first-launch-choices">
              <button
                type="button"
                className="workspace-first-launch-card"
                data-first-launch-choice="organization"
                onClick={() => setStep("join")}
              >
                <span className="workspace-first-launch-card-icon" aria-hidden="true">
                  <DesktopIcon name="teams" size={18} />
                </span>
                <span className="workspace-first-launch-card-title">
                  Join my organization
                </span>
                <span className="workspace-first-launch-card-detail">
                  Enter your organization&apos;s address or invite link and sign in with
                  its identity provider.
                </span>
              </button>
              <button
                type="button"
                className="workspace-first-launch-card"
                data-first-launch-choice="local"
                onClick={() => controller?.chooseLocal()}
              >
                <span className="workspace-first-launch-card-icon" aria-hidden="true">
                  <DesktopIcon name="device" size={18} />
                </span>
                <span className="workspace-first-launch-card-title">
                  Work on this Mac
                </span>
                <span className="workspace-first-launch-card-detail">
                  Start a local workspace just for you — no people or invites. You can
                  join an organization later.
                </span>
              </button>
            </div>
          </>
        ) : (
          <>
            <div>
              <Button
                variant="ghost"
                size="28"
                data-first-launch-action="back"
                onClick={() => setStep("choose")}
              >
                <DesktopIcon name="chevronLeft" size={14} />
                Back
              </Button>
            </div>
            <header className="workspace-first-launch-head">
              <h1 className="workspace-first-launch-title">Join your organization</h1>
              <p className="workspace-first-launch-subtitle">
                Enter your organization&apos;s address or invite link, then sign in with
                its identity provider.
              </p>
            </header>
            <div className="workspace-first-launch-join">
              <Suspense fallback={null}>
                <LazyAddOrganization
                  registry={registry}
                  hostedReturn={hostedReturn}
                  openInBrowser={openUrl}
                  embedded
                  onDone={(gatewayId) => {
                    if (gatewayId) controller?.joinSucceeded(gatewayId)
                  }}
                />
              </Suspense>
            </div>
          </>
        )}
      </div>
    </main>
  )
}
