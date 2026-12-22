import { useContext, useEffect, useMemo, useRef, useState } from "react"
import type { AppCapability, InstalledApp } from "@nessa/client"
import {
  installedAppHasCredential,
  onInstalledAppsChanged,
  removeInstalledApp,
  runningInstalledApps,
  setInstalledAppGrant,
  stopInstalledApp,
  type DesktopGrant,
} from "../../../host"
import {
  AppSignedOutError,
  GatewayReplacedError,
  type AppChangeGateway,
} from "../adapters/installed-apps-gateway"
import {
  appMayRun,
  appSignsIn,
  handAppCredential,
  openStandaloneApp,
} from "../adapters/open-standalone-app"
import type { AppChanges } from "../model/app-changes"
import { InstalledAppsContext } from "./installed-apps-context"

export interface AppChangesHeld {
  readonly state: AppChanges
  readonly isRunning: (app: InstalledApp) => boolean
  readonly dismiss: () => void
  readonly open: (appId: string) => void
  readonly stop: (appId: string) => void
  readonly pin: (appId: string, sidebar: boolean) => void
  readonly turnGrant: (appId: string, request: DesktopGrant, on: boolean) => void
  readonly turnPermission: (appId: string, permission: AppCapability, on: boolean) => void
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
    const revoked = await failureOf(gateway.revokeCredentials(appId, requestId()))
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

async function changePermission(
  gateway: AppChangeGateway,
  requestId: () => string,
  appId: string,
  permission: AppCapability,
  on: boolean,
): Promise<void> {
  const signsIn = (await installedAppHasCredential(appId)) && (await appMayRun(appId))
  gateway.ensureLive()
  const refused = await failureOf(
    gateway.setPermission(appId, permission, on, requestId()),
  )
  gateway.ensureLive()
  if (signsIn)
    try {
      const { package: pkg, review } = await gateway.read(appId)
      if (appSignsIn(review))
        await handAppCredential(gateway, appId, pkg, review.digest, requestId)
    } catch (cause) {
      if (cause instanceof GatewayReplacedError) throw cause
      throw new AppSignedOutError(appId, cause)
    }
  if (refused !== undefined) throw refused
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

  const listedAtFirst = useRef(listing.kind !== "reading")
  useEffect(() => {
    if (listedAtFirst.current) refresh()
  }, [refresh])

  return useMemo(() => {
    const { state, run, dismiss } = changes
    return {
      state,
      dismiss,
      isRunning: (app) => windows.includes(app.appId) || !!app.running,
      open: (appId) =>
        void run({ appId, change: "open" }, (from) =>
          openStandaloneApp(from, appId, requestId),
        ),
      stop: (appId) =>
        void run({ appId, change: "stop" }, async (from) => {
          await stopInstalledApp(appId)
          await from.stop(appId, requestId()).finally(refresh)
        }),
      pin: (appId, sidebar) =>
        void run({ appId, change: "pin" }, () => setMounted(appId, sidebar)),
      turnGrant: (appId, request, on) =>
        void run({ appId, change: "grant" }, (from) =>
          changeGrant(from, requestId, appId, request, on),
        ),
      turnPermission: (appId, permission, on) =>
        void run({ appId, change: "permission" }, (from) =>
          changePermission(from, requestId, appId, permission, on).finally(refresh),
        ),
      uninstall: (appId) =>
        void run({ appId, change: "uninstall" }, async (from) => {
          await stopInstalledApp(appId)
          await from.uninstall(appId, requestId()).finally(refresh)
          await removeInstalledApp(appId)
        }),
    }
  }, [changes, refresh, requestId, setMounted, windows])
}
