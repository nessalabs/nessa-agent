import { useEffect, useState, type ReactNode } from "react"
import type { InstalledPlugin } from "@nessa/client/internal"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { installedAppGrants, type InstalledAppGrants } from "../../../host"
import { Group, ItemRow, RowAction, Toggle } from "../../settings/ui/settings-controls"
import { chatsLine, runningChange, type AppChange } from "../model/app-changes"
import { namedAsk } from "../model/ask-words"
import { setupIsLive, unfinishedSetup } from "../model/setup-sheet"
import { asksForSidebar, mayHaveSidebarRow } from "../model/app-views"
import type { AppChangesHeld } from "./use-app-changes"

export function AppRunButton({
  app,
  changes,
}: {
  app: InstalledPlugin
  changes: AppChangesHeld
}) {
  if (!setupIsLive(app.setup)) return null
  const change = runningChange(changes.state, app.pluginId)
  const busy = change === "open" || change === "stop"
  const running = change === "stop" || (change !== "open" && changes.isRunning(app))
  const own = (
    <Button
      size="sm"
      variant={running ? "tinted" : undefined}
      aria-busy={busy || undefined}
      disabled={changes.state.running !== undefined && !busy}
      onClick={() => (running ? changes.stop(app.pluginId) : changes.open(app.pluginId))}
      data-installed-app-open={running ? undefined : app.pluginId}
      data-installed-app-stop={running ? app.pluginId : undefined}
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
  if (!asksForSidebar(app.views)) return own
  return (
    <>
      {running ? own : null}
      <Button
        size="sm"
        disabled={changes.state.running !== undefined && app.mountedSidebar !== true}
        onClick={() => changes.show(app)}
        data-installed-app-open={app.pluginId}
      >
        Open
      </Button>
    </>
  )
}

export function AppStanding({ app }: { app: InstalledPlugin }) {
  const live = setupIsLive(app.setup)
  const said = live ? chatsLine(app) : unfinishedSetup
  if (said === undefined) return null
  return (
    <span
      className="settings-plugin-line"
      data-installed-app-standing={app.pluginId}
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
  children,
}: {
  app: InstalledPlugin
  name: string
  changes: AppChangesHeld
  children?: ReactNode
}) {
  const { pluginId: appId } = app
  const [asking, setAsking] = useState(false)
  const live = setupIsLive(app.setup)
  const change = runningChange(changes.state, appId)
  const heldBy = (own: AppChange) => changes.state.running !== undefined && change !== own
  return (
    <div
      className="settings-installed-app"
      data-installed-app={appId}
      data-installed-app-unset={live ? undefined : ""}
      data-installed-app-running={changes.isRunning(app) ? "" : undefined}
      data-installed-app-changing={changes.state.running?.change}
    >
      {live && (mayHaveSidebarRow(app) || app.mountedSidebar === true) ? (
        <Group>
          <ItemRow
            label="Show in the sidebar"
            control={
              <Toggle
                checked={app.mountedSidebar === true}
                disabled={heldBy("pin")}
                onChange={(on) => changes.pin(appId, on)}
              />
            }
            data-installed-app-mount={appId}
          />
        </Group>
      ) : null}
      {live ? children : null}
      {live ? <AppOnThisComputer app={app} changes={changes} heldBy={heldBy} /> : null}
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
              <Button variant="tinted" data-uninstall-cancel="">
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

function AppOnThisComputer({
  app,
  changes,
  heldBy,
}: {
  app: InstalledPlugin
  changes: AppChangesHeld
  heldBy: (own: AppChange) => boolean
}) {
  const { pluginId: appId, digest } = app
  const { ended, running } = changes.state
  const [here, setHere] = useState<InstalledAppGrants>()
  const [turning, setTurning] = useState<string>()
  useEffect(() => {
    let current = true
    void installedAppGrants(appId).then(
      (read) => {
        if (current) setHere(read)
      },
      () => {
        if (current) setHere(undefined)
      },
    )
    return () => {
      current = false
    }
  }, [appId, digest, ended])
  if (here === undefined || here.requested.length === 0) return null
  return (
    <section className="settings-plugin-parts" data-installed-app-grants={appId}>
      <h3 className="settings-plugin-parts-heading">
        Asks for on this computer
        <span>{here.requested.length}</span>
      </h3>
      <Group>
        {here.requested.map((ask) => {
          const { label, caution } = namedAsk(ask)
          return (
            <ItemRow
              key={ask}
              label={label}
              detail={caution}
              control={
                <Toggle
                  checked={here.granted.includes(ask)}
                  disabled={heldBy("grant") || (running !== undefined && turning !== ask)}
                  onChange={(on) => {
                    setTurning(ask)
                    changes.turnGrant(appId, ask, on)
                  }}
                />
              }
              data-installed-app-ask={ask}
            />
          )
        })}
      </Group>
    </section>
  )
}
