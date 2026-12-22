import { useContext, useEffect, useState } from "react"
import type { AppPermissions, InstalledApp } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import { Dialog, DialogClose } from "@nessa-ui/react/dialog"
import { installedAppGrants } from "../../../host"
import { Group, ItemRow, RowAction, Toggle } from "../../settings/ui/settings-controls"
import { chatsLine, runningChange, type AppChange } from "../model/app-changes"
import { namedAsk, setupIsLive, unfinishedSetup } from "../model/setup-sheet"
import { InstalledAppsContext } from "./installed-apps-context"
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
      disabled={changes.state.running !== undefined && !busy}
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
  const said = live ? chatsLine(app) : unfinishedSetup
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
  const heldBy = (own: AppChange) => changes.state.running !== undefined && change !== own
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
                checked={app.mountedSidebar === true}
                disabled={heldBy("pin")}
                onChange={(on) => changes.pin(appId, on)}
              />
            }
            data-installed-app-mount={appId}
          />
        </Group>
      ) : null}
      {live ? <AppMay app={app} changes={changes} heldBy={heldBy} /> : null}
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

interface AppMayAnswer {
  readonly inNessa: AppPermissions | undefined
  readonly here: Awaited<ReturnType<typeof installedAppGrants>> | undefined
}

const valueOf = <T,>(settled: PromiseSettledResult<T>): T | undefined =>
  settled.status === "fulfilled" ? settled.value : undefined

function AppMay({
  app,
  changes,
  heldBy,
}: {
  app: InstalledApp
  changes: AppChangesHeld
  heldBy: (own: AppChange) => boolean
}) {
  const { appId, digest } = app
  const { ended } = changes.state
  const { gateway } = useContext(InstalledAppsContext)
  const [answer, setAnswer] = useState<AppMayAnswer>()
  useEffect(() => {
    if (!gateway) return
    let current = true
    void Promise.allSettled([gateway.permissions(appId), installedAppGrants(appId)]).then(
      ([inNessa, here]) => {
        if (current) setAnswer({ inNessa: valueOf(inNessa), here: valueOf(here) })
      },
    )
    return () => {
      current = false
    }
  }, [gateway, appId, digest, ended])
  if (!answer) return null
  const { inNessa, here } = answer
  const rows = [
    ...(inNessa?.requested ?? []).map((ask) => ({
      ask,
      on: !inNessa?.turnedOff.includes(ask),
      held: heldBy("permission"),
      turn: (on: boolean) => changes.turnPermission(appId, ask, on),
    })),
    ...(here?.requested ?? []).map((ask) => ({
      ask,
      on: here?.granted.includes(ask) ?? false,
      held: heldBy("grant"),
      turn: (on: boolean) => changes.turnGrant(appId, ask, on),
    })),
  ]
  return (
    <>
      {rows.length === 0 ? null : (
        <div className="settings-section" data-installed-app-grants={appId}>
          <Group
            title="It can"
            note={
              app.running ? "Changing this stops the chats it is running." : undefined
            }
          >
            {rows.map(({ ask, on, held, turn }) => {
              const { label, caution } = namedAsk(ask)
              return (
                <ItemRow
                  key={ask}
                  label={label}
                  detail={caution}
                  control={<Toggle checked={on} disabled={held} onChange={turn} />}
                  data-installed-app-ask={ask}
                />
              )
            })}
          </Group>
        </div>
      )}
      {inNessa ? null : (
        <p
          className="settings-plugins-note"
          role="status"
          data-installed-app-may-unread=""
        >
          Couldn’t read what it may do in Nessa.
        </p>
      )}
    </>
  )
}
