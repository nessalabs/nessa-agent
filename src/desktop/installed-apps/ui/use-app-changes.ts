import { useContext, useEffect, useMemo, useRef, useState } from "react"
import type { InstalledPlugin } from "@nessa/client/internal"
import {
  onInstalledAppsChanged,
  removeInstalledApp,
  runningInstalledApps,
  setInstalledAppGrant,
  type DesktopGrant,
} from "../../../host"
import { openAppInNessa } from "../../workspace/adapters/open-app"
import type { AppChangeGateway } from "../adapters/installed-apps-gateway"
import {
  appSignsIn,
  endAppCredentials,
  handAppCredential,
  openStandaloneApp,
  stopStandaloneApp,
} from "../adapters/open-standalone-app"
import type { AppChanges } from "../model/app-changes"
import { InstalledAppsContext } from "./installed-apps-context"

export interface AppChangesHeld {
  readonly state: AppChanges
  readonly isRunning: (app: InstalledPlugin) => boolean
  readonly dismiss: () => void
  readonly open: (appId: string) => void
  readonly show: (app: InstalledPlugin) => void
  readonly stop: (appId: string) => void
  readonly pin: (appId: string, sidebar: boolean) => void
  readonly turnGrant: (appId: string, request: DesktopGrant, on: boolean) => void
  readonly uninstall: (appId: string) => void
}

async function failureOf(work: Promise<unknown>): Promise<unknown> {
  return work.then(
    () => undefined,
    (cause: unknown) => cause,
  )
}

async function changeGrant(
  gateway: AppChangeGateway,
  requestId: () => string,
  appId: string,
  request: DesktopGrant,
  on: boolean,
): Promise<void> {
  if (request === "localCode" && !on) {
    const turned = await failureOf(setInstalledAppGrant(appId, request, on))
    const revoked = await failureOf(endAppCredentials(gateway, appId, requestId))
    const failed = turned ?? revoked
    if (failed !== undefined) throw failed
    return
  }
  const view = await setInstalledAppGrant(appId, request, on)
  if (request !== "localCode" || !view.granted.includes("localCode")) return
  const { package: pkg, review } = await gateway.read(appId)
  if (appSignsIn(review))
    await handAppCredential(gateway, appId, pkg, review.digest, requestId)
}

function useRunningApps(): readonly string[] {
  const [running, setRunning] = useState<readonly string[]>([])
  useEffect(() => {
    let live = true
    const read = () =>
      void runningInstalledApps().then((ids) => {
        if (live) setRunning(ids)
      })
    read()
    const listening = onInstalledAppsChanged(read)
    return () => {
      live = false
      void listening.then((stop) => stop())
    }
  }, [])
  return running
}

export function useAppChanges(): AppChangesHeld {
  const { requestId, listing, refresh, setMounted, changes } =
    useContext(InstalledAppsContext)
  const windows = useRunningApps()
  const { watch } = changes
  useEffect(() => watch(), [watch])

  const listedAtFirst = useRef(listing.kind !== "reading")
  useEffect(() => {
    if (listedAtFirst.current) refresh()
  }, [refresh])

  return useMemo(() => {
    const { state, run, dismiss } = changes
    return {
      state,
      dismiss,
      isRunning: (app) => windows.includes(app.pluginId) || !!app.running,
      open: (appId) =>
        void run({ appId, change: "open" }, (from) =>
          openStandaloneApp(from, appId, requestId),
        ),
      show: ({ pluginId: appId, mountedSidebar }) => {
        if (mountedSidebar) return openAppInNessa(appId)
        void run({ appId, change: "open" }, async () => {
          if (await setMounted(appId, true)) openAppInNessa(appId)
        })
      },
      stop: (appId) =>
        void run({ appId, change: "stop" }, async (from) => {
          await stopStandaloneApp(appId)
          await from.stop(appId, requestId()).finally(refresh)
        }),
      pin: (appId, sidebar) =>
        void run({ appId, change: "pin" }, () => setMounted(appId, sidebar)),
      turnGrant: (appId, request, on) =>
        void run({ appId, change: "grant" }, (from) =>
          changeGrant(from, requestId, appId, request, on),
        ),
      uninstall: (appId) =>
        void run({ appId, change: "uninstall" }, async (from) => {
          await stopStandaloneApp(appId)
          await from.uninstall(appId, requestId()).finally(refresh)
          await removeInstalledApp(appId)
        }),
    }
  }, [changes, refresh, requestId, setMounted, windows])
}
