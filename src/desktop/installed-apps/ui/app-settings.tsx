import { useEffect, useState } from "react"
import type { InstalledApp } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { installedAppGrants, type DesktopGrant } from "../../../host"
import { Group, ItemRow, RowAction, Toggle } from "../../settings/ui/settings-controls"
import { chatsLine, runningChange } from "../model/app-changes"
import { namedAsk, setupIsLive } from "../model/setup-sheet"
import type { AppChangesHeld } from "./use-app-changes"

export function AppRunButton({
  app,
  changes,
}: {
  app: InstalledApp
  changes: AppChangesHeld
}) {
  if (!setupIsLive(app.setup)) return null
  const change = runningChange(changes.state, app.appId)
  const busy = change === "open" || change === "stop"
  const running = change === "stop" || (change !== "open" && changes.isRunning(app))
  return (
    <Button
      size="sm"
      variant={running ? "tinted" : undefined}
      aria-busy={busy || undefined}
      onClick={() => (running ? changes.stop(app.appId) : changes.open(app.appId))}
      data-installed-app-open={running ? undefined : app.appId}
      data-installed-app-stop={running ? app.appId : undefined}
    >
      {change === "stop"
        ? "Stopping…"
        : change === "open"
          ? "Opening…"
          : running
            ? "Stop"
            : "Open"}
    </Button>
  )
}

export function AppStanding({ app }: { app: InstalledApp }) {
  const live = setupIsLive(app.setup)
  const said = live ? chatsLine(app) : "Setup didn’t finish"
  if (said === undefined) return null
  return (
    <span
      className="settings-plugin-line"
      data-installed-app-standing={app.appId}
      data-problem={live ? undefined : ""}
    >
      {said}
    </span>
  )
}

export function AppSettings({
  app,
  name,
  changes,
}: {
  app: InstalledApp
  name: string
  changes: AppChangesHeld
}) {
  const { appId } = app
  const [asking, setAsking] = useState(false)
  const live = setupIsLive(app.setup)
  const change = runningChange(changes.state, appId)
  const heldBy = (own: typeof change) =>
    changes.state.running !== undefined && change !== own
  return (
    <div
      className="settings-installed-app"
      data-installed-app={appId}
      data-installed-app-unset={live ? undefined : ""}
      data-installed-app-running={changes.isRunning(app) ? "" : undefined}
      data-installed-app-changing={changes.state.running?.change}
    >
      {live ? (
        <Group>
          <ItemRow
            label="Show in the sidebar"
            control={
              <Toggle
                label="Show in the sidebar"
                checked={app.mountedSidebar === true}
                disabled={heldBy("pin")}
                onChange={(on) => changes.pin(appId, on)}
              />
            }
            data-installed-app-mount={appId}
          />
        </Group>
      ) : null}
      {live ? (
        <AppGrants
          appId={appId}
          ended={changes.state.ended}
          disabled={heldBy("grant")}
          turn={(request, on) => changes.turnGrant(appId, request, on)}
        />
      ) : null}
      <Group>
        <ItemRow
          label={`Uninstall ${name}`}
          control={
            <RowAction
              disabled={heldBy("uninstall")}
              onClick={() => setAsking(true)}
              data-installed-app-uninstall={appId}
            >
              {change === "uninstall" ? "Uninstalling…" : "Uninstall…"}
            </RowAction>
          }
        />
      </Group>
      <Dialog
        open={asking}
        onOpenChange={setAsking}
        size="sm"
        title={`Uninstall ${name}?`}
        description="Its project and chats are deleted, for good."
        showCloseButton={false}
        data-uninstall-app={appId}
        footer={
          <>
            <DialogClose asChild>
              <Button variant="outline" data-uninstall-cancel="">
                Cancel
              </Button>
            </DialogClose>
            <Button
              variant="destructive"
              onClick={() => {
                setAsking(false)
                changes.uninstall(appId)
              }}
              data-uninstall-confirm=""
            >
              Uninstall
            </Button>
          </>
        }
      />
    </div>
  )
}

type Grants = Awaited<ReturnType<typeof installedAppGrants>>

function AppGrants({
  appId,
  ended,
  disabled,
  turn,
}: {
  appId: string
  ended: number
  disabled: boolean
  turn: (request: DesktopGrant, on: boolean) => void
}) {
  const [grants, setGrants] = useState<Grants>()
  useEffect(() => {
    let current = true
    void installedAppGrants(appId).then(
      (read) => {
        if (current) setGrants(read)
      },
      () => undefined,
    )
    return () => {
      current = false
    }
  }, [appId, ended])
  if (!grants || grants.requested.length === 0) return null
  return (
    <div className="settings-section" data-installed-app-grants={appId}>
      <Group title="It can">
        {grants.requested.map((request) => {
          const { label, caution } = namedAsk(request)
          return (
            <ItemRow
              key={request}
              label={label}
              detail={caution}
              control={
                <Toggle
                  label={label}
                  checked={grants.granted.includes(request)}
                  disabled={disabled}
                  onChange={(on) => turn(request, on)}
                />
              }
            />
          )
        })}
      </Group>
    </div>
  )
}
