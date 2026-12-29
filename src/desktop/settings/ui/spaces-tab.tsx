import { Button } from "@nessa-ui/react/button"
import { Suspense, useContext, useEffect, useRef, useState } from "react"
import type { AwsSetupView } from "@nessa/client/internal"
import { useVisibilityPoll } from "../../../clock"
import { DevicesGatewayContext, awsTile, loadAwsSetup } from "../../devices"
import type { AwsSetupGateway } from "../../devices/adapters/aws-setup-gateway"
import { newestRead } from "../../devices/model/newest-read"
import type { AwsSetupProps } from "../../devices/ui/aws-setup"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { MacOrganization } from "../../org-link/ui/mac-organization"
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
import {
  Group,
  ItemRow,
  SettingsHeaderAction,
  SettingsPageChosen,
  useOwnHeader,
} from "./settings-controls"
import { usePageFocus } from "./use-page-focus"

const awsSurface = lazySurface<AwsSetupProps>("AWS setup", () =>
  loadAwsSetup().then((loaded) => ({ default: loaded.AwsSetup })),
)

function useOpenSetup(gateway: AwsSetupGateway): AwsSetupView | undefined {
  const [setup, setSetup] = useState<AwsSetupView>()
  const readRef = useRef(() => {})
  useEffect(() => {
    let live = true
    const reads = newestRead()
    readRef.current = () => {
      const turn = reads.ask()
      void gateway.read().then((answer) => {
        if (live && reads.take(turn) && answer.ok) setSetup(answer.value)
      })
    }
    readRef.current()
    return () => {
      live = false
    }
  }, [gateway])
  useVisibilityPoll({
    enabled: true,
    intervalMs: gateway.pollMs,
    onPoll: () => readRef.current(),
  })
  return setup
}

function TeamServer({
  gateway,
  onOpen,
}: {
  gateway: AwsSetupGateway
  onOpen: () => void
}) {
  const setup = useOpenSetup(gateway)
  const tile = setup && awsTile(setup)
  return (
    <Group title="Your own server">
      <ItemRow
        data-team-server={setup?.step ?? "none"}
        label="Nessa on AWS"
        detail={
          tile
            ? `${tile.said} · ${tile.kind}`
            : "A server for your team, in your own AWS account"
        }
        control={
          <Button variant="tinted" size="28" data-team-server-open="" onClick={onOpen}>
            {tile ? "Open…" : "Set up…"}
          </Button>
        }
      />
    </Group>
  )
}

function spaceDetail(workspace: GatewaySnapshot): string {
  const connection = workspaceConnectionLabel(workspace.status)
  return workspace.isLocal && connection === "Connected" ? "This device" : connection
}

export function SpacesTab() {
  const [aws, setAws] = useState(false)
  const gateway = useContext(DevicesGatewayContext)?.awsSetup
  const open = aws && gateway !== undefined
  const chosen = useContext(SettingsPageChosen)
  const [seen, setSeen] = useState(chosen)
  if (seen !== chosen) {
    setSeen(chosen)
    setAws(false)
  }
  usePageFocus(open ? "aws" : "teams", () =>
    open ? undefined : "[data-team-server-open]",
  )
  useOwnHeader(open)
  if (!open) return <Spaces aws={gateway} onAws={() => setAws(true)} />
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <awsSurface.Surface
          gateway={gateway}
          onBack={() => setAws(false)}
          onConnect={(address) => {
            setAws(false)
            openJoinOrganization(address)
          }}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}

function Spaces({ aws, onAws }: { aws: AwsSetupGateway | undefined; onAws: () => void }) {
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
          onClick={() => openJoinOrganization()}
        >
          Join a team…
        </Button>
      </SettingsHeaderAction>
      {workspaces.length > 0 ? (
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
              "data-space-status": workspace.status,
              "data-space-url": workspace.url,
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
      ) : null}
      <MacOrganization />
      {aws ? <TeamServer gateway={aws} onOpen={onAws} /> : null}
    </div>
  )
}
